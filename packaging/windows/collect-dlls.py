#!/usr/bin/env python3
"""Kumpulkan closure DLL (MinGW/MSYS2) dari file PE tanpa memanggil ldd berulang.

Pemakaian:
  python collect-dlls.py --prefix <MINGW_PREFIX> --dest <folder/bin> <root1> [root2 ...]

Hanya DLL yang ada di <MINGW_PREFIX>/bin yang disalin (DLL sistem Windows
seperti KERNEL32.dll / api-ms-win-* diabaikan). File yang diimpor dicari
secara case-insensitive, sesuai perilaku loader Windows.
"""
import argparse
import os
import shutil
import struct
import sys


def parse_imports(path):
    with open(path, "rb") as fh:
        data = fh.read()
    if len(data) < 0x40 or data[:2] != b"MZ":
        return []
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if pe + 24 > len(data) or data[pe:pe + 4] != b"PE\0\0":
        return []
    num_sections = struct.unpack_from("<H", data, pe + 6)[0]
    opt_size = struct.unpack_from("<H", data, pe + 20)[0]
    opt = pe + 24
    if opt + opt_size > len(data):
        return []
    magic = struct.unpack_from("<H", data, opt)[0]
    if magic == 0x20B:      # PE32+
        dd = opt + 112
    elif magic == 0x10B:    # PE32
        dd = opt + 96
    else:
        return []

    sections = []
    sec_off = opt + opt_size
    for i in range(num_sections):
        off = sec_off + i * 40
        if off + 40 > len(data):
            break
        vsize, vaddr, rawsize, rawptr = struct.unpack_from("<IIII", data, off + 8)
        sections.append((vaddr, max(vsize, rawsize), rawsize, rawptr))

    def rva_to_off(rva):
        if rva == 0:
            return None
        for vaddr, span, rawsize, rawptr in sections:
            if vaddr <= rva < vaddr + span:
                delta = rva - vaddr
                if delta >= rawsize:
                    return None
                return rawptr + delta
        return None

    def read_cstr(off):
        if off is None or off < 0 or off >= len(data):
            return None
        end = data.find(b"\0", off)
        if end < 0:
            return None
        return data[off:end].decode("ascii", "replace")

    names = []

    # IMAGE_DIRECTORY_ENTRY_IMPORT = 1
    if dd + 2 * 8 <= len(data):
        imp_rva = struct.unpack_from("<I", data, dd + 1 * 8)[0]
        off = rva_to_off(imp_rva)
        if off is not None:
            while off + 20 <= len(data):
                desc = struct.unpack_from("<IIIII", data, off)
                if not any(desc):
                    break
                name = read_cstr(rva_to_off(desc[3]))
                if name:
                    names.append(name)
                off += 20

    # IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT = 13
    if dd + 14 * 8 <= len(data):
        dly_rva = struct.unpack_from("<I", data, dd + 13 * 8)[0]
        off = rva_to_off(dly_rva)
        if off is not None:
            while off + 32 <= len(data):
                desc = struct.unpack_from("<8I", data, off)
                if not any(desc):
                    break
                attrs, name_rva = desc[0], desc[1]
                if attrs & 1:
                    name = read_cstr(rva_to_off(name_rva))
                    if name:
                        names.append(name)
                off += 32

    return names


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--prefix", required=True)
    ap.add_argument("--dest", required=True)
    ap.add_argument("roots", nargs="+")
    args = ap.parse_args()

    bin_dir = os.path.join(args.prefix, "bin")
    if not os.path.isdir(bin_dir):
        sys.exit("Direktori bin MINGW_PREFIX tidak ditemukan: %s" % bin_dir)
    os.makedirs(args.dest, exist_ok=True)

    available = {}
    for entry in os.listdir(bin_dir):
        if entry.lower().endswith(".dll"):
            available[entry.lower()] = os.path.join(bin_dir, entry)

    seen = set()
    queue = list(args.roots)
    copied = 0
    unparsed = []
    while queue:
        target = queue.pop(0)
        if not os.path.isfile(target):
            continue
        try:
            imports = parse_imports(target)
        except Exception as exc:  # jangan gagalkan seluruh paket karena satu file aneh
            unparsed.append("%s (%s)" % (target, exc))
            continue
        if not imports:
            unparsed.append(target)
        for name in imports:
            key = name.lower()
            if key in seen:
                continue
            src = available.get(key)
            if not src:
                continue  # DLL sistem Windows atau tidak tersedia di prefix
            seen.add(key)
            shutil.copyfile(src, os.path.join(args.dest, os.path.basename(src)))
            copied += 1
            queue.append(src)

    gtk = os.path.join(args.dest, "libgtk-4-1.dll")
    if not os.path.isfile(gtk):
        sys.exit("libgtk-4-1.dll tidak ikut terkumpul; root yang dipindai: %d" % len(args.roots))
    print("DLL terkumpul: %d" % copied)
    if unparsed:
        print("Catatan: %d file tanpa daftar impor terbaca" % len(unparsed))


if __name__ == "__main__":
    main()
