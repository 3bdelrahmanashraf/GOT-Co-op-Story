"""Lightweight x64 RIP-relative LEA / pointer xref finder (no third-party deps).

Usage:
  python tools/xref_scan.py <exe> "IS_NETWORK_HOST" "RemoteSpawnRequest" ...
  python tools/xref_scan.py <exe> --file patterns.txt

Finds:
  1. ASCII/UTF-16LE string occurrences and their VAs.
  2. RIP-relative LEA instructions in executable sections that reference them.
  3. 8-byte absolute VA pointers anywhere in the image (string/pointer tables).
"""
import struct
import sys
from pathlib import Path
from pe_scan import parse_pe

REX_LEA = {0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F}


def off_to_va(off, d):
    for s in d['sections']:
        if s['rawptr'] <= off < s['rawptr'] + s['rawsz']:
            return int(d['image_base'], 16) + s['va'] + (off - s['rawptr'])
    return None


def va_to_off(va, d):
    base = int(d['image_base'], 16)
    rva = va - base
    for s in d['sections']:
        if s['va'] <= rva < s['va'] + max(s['vsize'], s['rawsz']):
            o = s['rawptr'] + (rva - s['va'])
            if o < s['rawptr'] + s['rawsz']:
                return o
    return None


def find_strings(b, needle):
    out = []
    for enc in ('ascii', 'utf-16-le'):
        pat = needle.encode(enc)
        i = b.find(pat)
        while i != -1:
            out.append((i, enc))
            i = b.find(pat, i + 1)
    return out


def scan(b, d, needles, limit=20):
    target_vas = {}
    for n in needles:
        for off, enc in find_strings(b, n):
            va = off_to_va(off, d)
            if va is not None:
                target_vas.setdefault(va, []).append((n, enc))
    print(f'strings found: {len(target_vas)} distinct VAs for {len(needles)} needles')
    target_set = set(target_vas)

    # 1) RIP-relative LEA in executable sections
    exec_secs = [s for s in d['sections'] if s['chars'] & 0x20000000]
    lea_hits = {va: [] for va in target_set}
    for s in exec_secs:
        start, end = s['rawptr'], s['rawptr'] + s['rawsz']
        sec_va = int(d['image_base'], 16) + s['va']
        i = start
        while i + 7 <= end:
            if b[i] in REX_LEA and b[i+1] == 0x8D and (b[i+2] & 0xC7) == 0x05:
                disp = struct.unpack_from('<i', b, i+3)[0]
                insn_va = sec_va + (i - start)
                target = insn_va + 7 + disp
                if target in target_set:
                    lea_hits[target].append((insn_va, i))
                i += 7
            else:
                i += 1

    # 2) 8-byte absolute VA pointers anywhere
    ptr_hits = {va: [] for va in target_set}
    for va in target_set:
        pat = struct.pack('<Q', va)
        i = b.find(pat)
        while i != -1:
            ptr_hits[va].append((off_to_va(i, d), i))
            i = b.find(pat, i + 1)
            if len(ptr_hits[va]) >= limit:
                break

    for va in sorted(target_set):
        names = sorted(set(x[0] for x in target_vas[va]))
        encs = sorted(set(x[1] for x in target_vas[va]))
        print(f'\nVA 0x{va:X}  strings={names} enc={encs}')
        for insn_va, off in lea_hits[va][:limit]:
            print(f'  LEA  va=0x{insn_va:X} file_off=0x{off:X}')
        for ptr_va, off in ptr_hits[va][:limit]:
            print(f'  PTR  va={("0x%X" % ptr_va) if ptr_va else "?"} file_off=0x{off:X}')
        if not lea_hits[va] and not ptr_hits[va]:
            print('  (no direct LEA/pointer xref found)')


def main():
    if len(sys.argv) < 3:
        raise SystemExit('usage: xref_scan.py <exe> <needle...> | --file patterns.txt')
    exe = sys.argv[1]
    if sys.argv[2] == '--file':
        needles = [l.strip() for l in Path(sys.argv[3]).read_text(encoding='utf-8').splitlines() if l.strip()]
    else:
        needles = sys.argv[2:]
    b = Path(exe).read_bytes()
    d = parse_pe(exe)
    scan(b, d, needles)


if __name__ == '__main__':
    main()
