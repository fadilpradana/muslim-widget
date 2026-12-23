#!/usr/bin/env python3
"""Buat file .ico multi-ukuran dari beberapa PNG (PNG-in-ICO, Windows Vista+).

Pemakaian: make-ico.py <keluaran.ico> <ikon1.png> [ikon2.png ...]
"""
import struct
import sys


def png_size(data: bytes):
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("bukan PNG")
    return struct.unpack(">II", data[16:24])


def main(argv):
    if len(argv) < 3:
        print("Pemakaian: make-ico.py <keluaran.ico> <png...>", file=sys.stderr)
        return 2
    out_path, inputs = argv[1], argv[2:]
    entries = []
    for path in inputs:
        with open(path, "rb") as fh:
            data = fh.read()
        w, h = png_size(data)
        if w > 256 or h > 256:
            continue
        entries.append((w, h, data))
    if not entries:
        print("Tidak ada PNG valid untuk dijadikan ICO", file=sys.stderr)
        return 1
    entries.sort(key=lambda e: (e[0], e[1]))
    header = struct.pack("<HHH", 0, 1, len(entries))
    offset = 6 + 16 * len(entries)
    directory = b""
    blobs = b""
    for w, h, data in entries:
        directory += struct.pack(
            "<BBBBHHII",
            0 if w >= 256 else w,
            0 if h >= 256 else h,
            0,
            0,
            1,
            32,
            len(data),
            offset,
        )
        blobs += data
        offset += len(data)
    with open(out_path, "wb") as fh:
        fh.write(header + directory + blobs)
    print(f"ICO dibuat: {out_path} ({len(entries)} ukuran)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
