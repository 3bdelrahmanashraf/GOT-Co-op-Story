"""Extract the runtime-initialized named fact descriptors from GhostOfTsushima.exe.

The descriptors live in zero-initialized .data (VA 0x1418D89F0, 0x88 stride) and are
populated by init code (~0x14031A000-0x14031C28A in build 1053.3.0612.1334):
  +0x00  const char* name
  +0x10  uint64 name_hash
  +0x18  uint64 (-1)
  +0x20  packed type/flags qword
  +0x50  uint32/64 (-1)
  +0x58  image pointer
  +0x80  uint32 (-1)

This scanner reads RIP-relative absolute stores in .text (read-only static analysis)
and reconstructs the descriptor table without launching the game.

Usage:
  python tools/fact_init_scan.py <GhostOfTsushima.exe> [--start 0x1418D89F0] [--stride 0x88]
"""
import argparse
import re
import struct
import sys
from collections import defaultdict
from pathlib import Path
from pe_scan import parse_pe


def va_to_off(va, d):
    base = int(d['image_base'], 16) if isinstance(d['image_base'], str) else int(d['image_base'])
    rva = va - base
    for s in d['sections']:
        if s['va'] <= rva < s['va'] + max(s['vsize'], s['rawsz']):
            o = s['rawptr'] + (rva - s['va'])
            if o < s['rawptr'] + s['rawsz']:
                return o
    return None


def ascii_at(b, va, d, maxlen=96):
    off = va_to_off(va, d)
    if off is None or off >= len(b):
        return None
    end = b.find(b'\0', off, min(len(b), off + maxlen))
    if end < 0:
        return None
    raw = b[off:end]
    if len(raw) < 2 or not all(0x20 <= c <= 0x7e for c in raw):
        return None
    return raw.decode('ascii')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('exe')
    ap.add_argument('--start', default='0x1418D89F0')
    ap.add_argument('--stride', default='0x88')
    ap.add_argument('--max', type=int, default=4096)
    ap.add_argument('--grep', help='case-insensitive substring filter')
    a = ap.parse_args()
    start = int(a.start, 16)
    stride = int(a.stride, 16)

    b = Path(a.exe).read_bytes()
    d = parse_pe(a.exe)
    base = int(d['image_base'], 16) if isinstance(d['image_base'], str) else int(d['image_base'])
    text = next(s for s in d['sections'] if s['name'] == '.text')
    lo, hi = text['rawptr'], text['rawptr'] + text['rawsz']

    # stores[abs_va] = (store_insn_va, kind, imm_or_none)
    stores = {}
    # Track the most recent "mov rax, imm64" or "lea rax, [rip+disp32]" by instruction VA.
    mov_rax_imm = {}
    i = lo
    while i + 11 <= hi:
        op = b[i]
        # 48 B8 imm64 : mov rax, imm64
        if op == 0x48 and b[i + 1] == 0xB8 and i + 10 <= hi:
            imm = struct.unpack_from('<Q', b, i + 2)[0]
            mov_rax_imm[i] = imm
            i += 10
            continue
        # 48 8D 05 disp32 : lea rax, [rip+disp32]
        if op == 0x48 and b[i + 1] == 0x8D and b[i + 2] == 0x05:
            insn_va = base + text['va'] + (i - text['rawptr'])
            disp = struct.unpack_from('<i', b, i + 3)[0]
            mov_rax_imm[i] = insn_va + 7 + disp
            i += 7
            continue
        # 48 89 05 disp32 : mov [rip+disp32], rax
        if op == 0x48 and b[i + 1] == 0x89 and b[i + 2] == 0x05:
            insn_va = base + text['va'] + (i - text['rawptr'])
            disp = struct.unpack_from('<i', b, i + 3)[0]
            target = insn_va + 7 + disp
            if start <= target < start + a.max * stride:
                # nearest preceding mov rax, imm64 within 24 bytes
                imm = None
                for k in range(i - 1, max(lo, i - 24), -1):
                    if k in mov_rax_imm:
                        imm = mov_rax_imm[k]
                        break
                stores[target] = (insn_va, 'qword', imm)
            i += 7
            continue
        # 48 C7 05 disp32 imm32 : mov qword [rip+disp32], imm32
        if op == 0x48 and b[i + 1] == 0xC7 and b[i + 2] == 0x05:
            insn_va = base + text['va'] + (i - text['rawptr'])
            disp = struct.unpack_from('<i', b, i + 3)[0]
            imm = struct.unpack_from('<i', b, i + 7)[0]
            target = insn_va + 11 + disp
            if start <= target < start + a.max * stride:
                stores[target] = (insn_va, 'qword_imm', imm & 0xFFFFFFFFFFFFFFFF if imm >= 0 else imm)
            i += 11
            continue
        # C7 05 disp32 imm32 : mov dword [rip+disp32], imm32
        if op == 0xC7 and b[i + 1] == 0x05:
            insn_va = base + text['va'] + (i - text['rawptr'])
            disp = struct.unpack_from('<i', b, i + 3)[0]
            imm = struct.unpack_from('<i', b, i + 6)[0]
            target = insn_va + 10 + disp
            if start <= target < start + a.max * stride:
                stores[target] = (insn_va, 'dword_imm', imm & 0xFFFFFFFF)
            i += 10
            continue
        i += 1

    desc = defaultdict(dict)
    for va, (insn_va, kind, imm) in stores.items():
        idx, rem = divmod(va - start, stride)
        if rem < 0x88:
            desc[idx][rem] = (insn_va, kind, imm)

    rows = []
    for idx in sorted(desc):
        d0 = desc[idx]
        if 0x00 not in d0 or 0x10 not in d0:
            continue
        name_va = d0[0x00][2]  # mov rax, imm64 preceding mov [+0x00], rax
        name = ascii_at(b, name_va, d) if isinstance(name_va, int) and name_va > base else None
        if not name:
            continue
        hash_val = d0[0x10][2]
        rows.append((idx, start + idx * stride, name, name_va, hash_val, d0))

    print(f'fact descriptors: {len(rows)}  table=0x{start:X}..0x{start + len(rows) * stride:X}'
          f'  stride=0x{stride:X}  static_stores={len(stores)}')
    needle = a.grep.lower() if a.grep else None
    for idx, va, name, name_va, hash_val, d0 in rows:
        if needle and needle not in name.lower():
            continue
        type_q = d0.get(0x28, (0, '', None))[2]
        tag = d0.get(0x20, (0, '', None))[2]
        getter = d0.get(0x58, (0, '', None))[2]
        print(f'[{idx:03d}] 0x{va:X} "{name}" str=0x{name_va:X}'
              f' hash=0x{(hash_val or 0) & 0xFFFFFFFFFFFFFFFF:016X}'
              f' tag={tag} type={hex(type_q) if isinstance(type_q, int) else type_q}'
              f' getter=0x{getter:X}' if isinstance(getter, int) else
              f'[{idx:03d}] 0x{va:X} "{name}" str=0x{name_va:X}'
              f' hash=0x{(hash_val or 0) & 0xFFFFFFFFFFFFFFFF:016X}'
              f' tag={tag} type={hex(type_q) if isinstance(type_q, int) else type_q}'
              f' getter={getter}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
