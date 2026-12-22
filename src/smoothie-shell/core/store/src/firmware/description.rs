use std::mem;

use quick_xml::Reader;
use quick_xml::events::Event;

const PARAGRAPH: &[u8] = b"p";
const LIST_ITEM: &[u8] = b"li";
const LISTS: [&[u8]; 2] = [b"ul", b"ol"];
const LIST_ITEM_MARK: &str = "• ";
const BETWEEN_ITEMS: &str = "\n";

#[derive(Default)]
struct Paragraphs {
    done: Vec<String>,
    open: String,
    items: Vec<String>,
    in_list: bool,
}

impl Paragraphs {
    fn taken_text(&mut self) -> Option<String> {
        let words: Vec<&str> = self.open.split_whitespace().collect();
        let text = words.join(" ");
        self.open.clear();
        (!text.is_empty()).then_some(text)
    }

    fn end_paragraph(&mut self) {
        if let Some(text) = self.taken_text() {
            self.done.push(text);
        }
    }

    fn end_item(&mut self) {
        if let Some(text) = self.taken_text() {
            self.items.push(format!("{LIST_ITEM_MARK}{text}"));
        }
    }

    fn start_list(&mut self) {
        self.end_paragraph();
        self.in_list = true;
    }

    fn end_list(&mut self) {
        self.end_item();
        self.in_list = false;
        if !self.items.is_empty() {
            self.done
                .push(mem::take(&mut self.items).join(BETWEEN_ITEMS));
        }
    }

    fn finished(mut self) -> Vec<String> {
        if self.in_list {
            self.end_list();
        } else {
            self.end_paragraph();
        }
        self.done
    }
}

#[must_use]
pub(super) fn paragraphs(markup: &str) -> Vec<String> {
    let wrapped = format!("<description>{markup}</description>");
    let mut reader = Reader::from_str(&wrapped);
    let mut paragraphs = Paragraphs::default();
    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => match start.name().as_ref() {
                PARAGRAPH => paragraphs.end_paragraph(),
                LIST_ITEM => paragraphs.end_item(),
                name if LISTS.contains(&name) => paragraphs.start_list(),
                _ => {}
            },
            Ok(Event::End(end)) => match end.name().as_ref() {
                PARAGRAPH => paragraphs.end_paragraph(),
                LIST_ITEM => paragraphs.end_item(),
                name if LISTS.contains(&name) => paragraphs.end_list(),
                _ => {}
            },
            Ok(Event::Text(text)) => match text.unescape() {
                Ok(unescaped) => paragraphs.open.push_str(&unescaped),
                Err(_) => paragraphs.open.push_str(&String::from_utf8_lossy(&text)),
            },
            Ok(Event::Eof) | Err(_) => return paragraphs.finished(),
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_stay_apart_and_a_list_is_one_paragraph_of_marked_items() {
        let markup = "<p>Fixes two bugs:</p><ul><li>Fan  noise</li><li>Sleep &amp; wake</li></ul>\
                      <p>Install it soon.</p>";
        assert_eq!(
            paragraphs(markup),
            [
                "Fixes two bugs:",
                "• Fan noise\n• Sleep & wake",
                "Install it soon."
            ]
        );
    }

    #[test]
    fn inline_markup_leaves_only_its_words() {
        assert_eq!(
            paragraphs("<p>Fixes the <em>flux</em> capacitor.</p>"),
            ["Fixes the flux capacitor."]
        );
    }

    #[test]
    fn text_without_markup_is_kept() {
        assert_eq!(paragraphs("Plain words"), ["Plain words"]);
    }

    #[test]
    fn broken_markup_keeps_what_was_read() {
        assert_eq!(paragraphs("<p>First</p><p>Second"), ["First", "Second"]);
        assert_eq!(paragraphs("<ul><li>One</li><li>Two"), ["• One\n• Two"]);
    }

    #[test]
    fn text_that_cannot_be_unescaped_is_kept_as_written() {
        assert_eq!(
            paragraphs("<p>Quieter&nbsp;fan</p><p>Next</p>"),
            ["Quieter&nbsp;fan", "Next"]
        );
    }
}
