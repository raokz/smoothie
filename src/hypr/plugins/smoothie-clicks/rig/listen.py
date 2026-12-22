"""python3 -I listen.py SOCKET OUT: writes each strike smoothie-clicks sends to OUT, one line each."""

import socket
import struct
import sys

KINDS = ["key", "space", "enter", "backspace", "button", "right"]

with socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET) as heard, open(sys.argv[2], "w", buffering=1) as out:
    heard.connect(sys.argv[1])
    print("connected", file=out)
    while strike := heard.recv(64):
        kind, motion, pair = struct.unpack("=BBH", strike)
        print(KINDS[kind], "up" if motion else "down", pair, file=out)
    print("gone", file=out)
