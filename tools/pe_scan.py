import struct
import sys
import json
from pathlib import Path

# Minimal PE import/export/section scanner (no third-party deps).

def u16(b, o):
    return struct.unpack_from('<H', b, o)[0]

def u32(b, o):
    return struct.unpack_from('<I', b, o)[0]

def u64(b, o):
    return struct.unpack_from('<Q', b, o)[0]


def read_cstr(b, o, limit=512):
    out = []
    i = o
    while i < len(b) and len(out) < limit:
        c = b[i]
        if c == 0:
            break
        if 32 <= c < 127:
            out.append(chr(c))
        else:
            break
        i += 1
    return ''.join(out) if out else None


def parse_pe(path):
    b = Path(path).read_bytes()
    if b[:2] != b'MZ':
        raise SystemExit('not MZ')
    pe = u32(b, 0x3C)
    if b[pe:pe+4] != b'PE\0\0':
        raise SystemExit('not PE')
    machine = u16(b, pe+4)
    num_sections = u16(b, pe+6)
    opt_size = u16(b, pe+20)
    opt = pe + 24
    magic = u16(b, opt)
    is64 = magic == 0x20B
    if is64:
        image_base = u64(b, opt+24)
        data_dir_off = opt + 112
    else:
        image_base = u32(b, opt+28)
        data_dir_off = opt + 96
    num_dirs = u32(b, data_dir_off - 4)
    dirs = []
    for i in range(min(num_dirs, 16)):
        rva = u32(b, data_dir_off + i*8)
        size = u32(b, data_dir_off + i*8 + 4)
        dirs.append({'rva': rva, 'size': size})
    # sections
    sec_off = opt + opt_size
    sections = []
    for i in range(num_sections):
        so = sec_off + i*40
        name = b[so:so+8].rstrip(b'\0').decode('latin1', 'ignore')
        vsize = u32(b, so+8)
        va = u32(b, so+12)
        rawsz = u32(b, so+16)
        rawptr = u32(b, so+20)
        chars = u32(b, so+36)
        sections.append({'name': name, 'vsize': vsize, 'va': va, 'rawsz': rawsz, 'rawptr': rawptr, 'chars': chars})

    def rva_to_off(rva):
        for s in sections:
            if s['va'] <= rva < s['va'] + max(s['vsize'], s['rawsz']):
                return rva - s['va'] + s['rawptr']
        return None

    imports = []
    if len(dirs) > 1 and dirs[1]['rva']:
        off = rva_to_off(dirs[1]['rva'])
        if off is not None:
            i = off
            while i + 20 <= len(b):
                oft = u32(b, i)
                name_rva = u32(b, i+12)
                ft = u32(b, i+16)
                if oft == 0 and name_rva == 0 and ft == 0:
                    break
                dll = read_cstr(b, rva_to_off(name_rva) or 0) if name_rva else None
                funcs = []
                thunk_rva = oft or ft
                toff = rva_to_off(thunk_rva) if thunk_rva else None
                if toff is not None:
                    step = 8 if is64 else 4
                    for n in range(2000):
                        if toff + step > len(b):
                            break
                        val = u64(b, toff) if is64 else u32(b, toff)
                        if val == 0:
                            break
                        ordinal_flag = (val >> 63) if is64 else (val >> 31)
                        if ordinal_flag:
                            funcs.append({'ordinal': val & 0xFFFF})
                        else:
                            hint_rva = val & 0x7FFFFFFF
                            noff = rva_to_off(hint_rva)
                            if noff is not None and noff + 2 < len(b):
                                hint = u16(b, noff)
                                name = read_cstr(b, noff+2)
                                funcs.append({'hint': hint, 'name': name})
                            else:
                                funcs.append({'rva': hint_rva})
                        toff += step
                imports.append({'dll': dll, 'count': len(funcs), 'functions': funcs[:200]})
                i += 20
    exports = []
    if len(dirs) > 0 and dirs[0]['rva']:
        off = rva_to_off(dirs[0]['rva'])
        if off is not None:
            name_rva = u32(b, off+12)
            num_funcs = u32(b, off+20)
            num_names = u32(b, off+24)
            funcs_rva = u32(b, off+28)
            names_rva = u32(b, off+32)
            ords_rva = u32(b, off+36)
            dll_name = read_cstr(b, rva_to_off(name_rva) or 0) if name_rva else None
            names = []
            for i in range(min(num_names, 5000)):
                nr = u32(b, (rva_to_off(names_rva) or 0) + i*4)
                nm = read_cstr(b, rva_to_off(nr) or 0) if nr else None
                if nm:
                    names.append(nm)
            exports = {'dll_name': dll_name, 'num_funcs': num_funcs, 'num_names': num_names, 'names': names[:500]}
    return {
        'path': str(path),
        'size': len(b),
        'machine': hex(machine),
        'is64': is64,
        'image_base': hex(image_base),
        'sections': sections,
        'imports': imports,
        'exports': exports,
    }


def main():
    if len(sys.argv) < 3:
        print('usage: pe_scan.py <imports|strings> <file> [out.json]')
        sys.exit(2)
    cmd = sys.argv[1]
    path = sys.argv[2]
    if cmd == 'imports':
        data = parse_pe(path)
        out = sys.argv[3] if len(sys.argv) > 3 else None
        txt = json.dumps(data, indent=2)
        if out:
            Path(out).write_text(txt, encoding='utf-8')
            print(out)
        else:
            print(txt)
    elif cmd == 'strings':
        b = Path(path).read_bytes()
        minlen = int(sys.argv[3]) if len(sys.argv) > 3 else 6
        out = sys.argv[4] if len(sys.argv) > 4 else None
        # ascii
        res = []
        cur = []
        for c in b:
            if 32 <= c < 127:
                cur.append(chr(c))
            else:
                if len(cur) >= minlen:
                    res.append(''.join(cur))
                cur = []
        if len(cur) >= minlen:
            res.append(''.join(cur))
        # utf-16le (simple)
        i = 0
        cur = []
        while i + 1 < len(b):
            c = b[i]
            if b[i+1] == 0 and 32 <= c < 127:
                cur.append(chr(c))
                i += 2
            else:
                if len(cur) >= minlen:
                    res.append(''.join(cur))
                cur = []
                i += 1
        if len(cur) >= minlen:
            res.append(''.join(cur))
        # dedupe preserve order
        seen = set()
        uniq = []
        for s in res:
            if s not in seen:
                seen.add(s)
                uniq.append(s)
        text = '\n'.join(uniq)
        if out:
            Path(out).write_text(text, encoding='utf-8')
            print(out, len(uniq))
        else:
            print(text)
    else:
        raise SystemExit('unknown cmd')

if __name__ == '__main__':
    main()
