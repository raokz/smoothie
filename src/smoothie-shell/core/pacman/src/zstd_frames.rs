use std::io;
use std::io::BufRead;
use std::io::Read;

use ruzstd::decoding::BlockDecodingStrategy;
use ruzstd::decoding::FrameDecoder;
use ruzstd::decoding::errors::FrameDecoderError;
use ruzstd::decoding::errors::ReadFrameHeaderError;

const BLOCKS_PER_STEP: usize = 1;

pub(crate) struct ZstdFrames<R: BufRead> {
    source: R,
    frame: FrameDecoder,
}

impl<R: BufRead> ZstdFrames<R> {
    pub(crate) fn new(mut source: R) -> Result<ZstdFrames<R>, FrameDecoderError> {
        let mut frame = FrameDecoder::new();
        started_frame(&mut source, &mut frame)?;
        Ok(ZstdFrames { source, frame })
    }
}

impl<R: BufRead> Read for ZstdFrames<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.frame.can_collect() > 0 || buffer.is_empty() {
                return self.frame.read(buffer);
            }
            if !self.frame.is_finished() {
                self.frame
                    .decode_blocks(
                        &mut self.source,
                        BlockDecodingStrategy::UptoBlocks(BLOCKS_PER_STEP),
                    )
                    .map_err(io::Error::other)?;
                continue;
            }
            if self.source.fill_buf()?.is_empty() {
                return Ok(0);
            }
            started_frame(&mut self.source, &mut self.frame).map_err(io::Error::other)?;
        }
    }
}

fn started_frame(
    source: &mut impl BufRead,
    frame: &mut FrameDecoder,
) -> Result<(), FrameDecoderError> {
    loop {
        match frame.init(&mut *source) {
            Err(FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::SkipFrame {
                length,
                ..
            })) => skipped(source, u64::from(length))?,
            started => return started,
        }
    }
}

fn skipped(source: &mut impl BufRead, length: u64) -> Result<(), FrameDecoderError> {
    let copied = io::copy(&mut (&mut *source).take(length), &mut io::sink())
        .map_err(|_| FrameDecoderError::FailedToSkipFrame)?;
    if copied < length {
        return Err(FrameDecoderError::FailedToSkipFrame);
    }
    Ok(())
}
