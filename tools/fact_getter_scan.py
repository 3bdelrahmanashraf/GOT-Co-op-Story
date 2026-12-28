"""Batch-disassemble the live fact-getter thunks dumped by fact_value_probe.cpp.

Reads research/_local/loader-logs/fact-value-probe.log (produced by the read-only
runtime probe), extracts each descriptor's preferred-VA getter address, and runs
one rizin batch to disassemble the first instructions of each thunk.

Read-only static analysis; no game files are modified.

Usage:
  python tools/fact_getter_scan.py [probe.log] [out.txt]
"""
import re
import subprocess
import sys
from pathlib import Path

RZ = Path('tools/rizin/rizin-win-installer-vs2019_static-64/bin/rizin.exe')
EXE = Path('E:/Ghost of Tu/Ghost of Tsushima DIRECTORS CUT Build 06132024/'
           'Ghost of Tsushima DIRECTORS CUT Build 06132024/'
           'Ghost of Tsushima DIRECTORS CUT/GhostOfTsushima.exe')
LOG = Path('research/_local/loader-logs/fact-value-probe.log')
OUT = Path('research/_local/fact-getters.txt')


def main():
    log = Path(sys.argv[1]) if len(sys.argv) > 1 else LOG
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else OUT
    text = log.read_text(errors='ignore')
    rows = re.findall(
        r'\[(\d+)\] .* "([^"]+)" .* getter=0x[0-9A-Fa-f]+ \(preferred=0x([0-9A-Fa-f]+)\)', text)
    cmds = []
    targets = []
    for idx, name, va in rows:
        v = int(va, 16)
        if v:
            cmds.append('pd 4 @ 0x%x' % v)
            targets.append((idx, name, v))
    args = [str(RZ), '-q', '-e', 'scr.color=0']
    for c in cmds:
        args += ['-c', c]
    args.append(str(EXE))
    p = subprocess.run(args, capture_output=True, text=True, errors='ignore')
    out.write_text(p.stdout, errors='ignore')

    # Paired readable report: descriptor index/name/getter -> first instructions.
    raw_lines = p.stdout.splitlines()
    blocks = [raw_lines[i:i + 4] for i in range(0, len(raw_lines), 4)]
    report = ['# Fact getter thunks (build 1053.3.0612.1334)', '',
              'Extracted from the read-only runtime descriptor dump (`fact_value_probe.cpp`)',
              'and disassembled with project-local rizin. Addresses are preferred VAs',
              '(image base `0x140000000`).', '',
              '| # | Fact | Getter VA | First instructions |',
              '| --- | --- | --- | --- |']
    for (idx, name, va), block in zip(targets, blocks):
        code = re.sub(r'\s+', ' ', '; '.join(
            x.strip().split(';')[0].strip().split(' ', 2)[-1]
            for x in block[:3])).strip().replace('|', '/')
        report.append(f'| {int(idx):03d} | `{name}` | `0x{va:X}` | `{code}` |')
    rep = Path('research/game-recon/fact-getters.md')
    rep.write_text('\n'.join(report) + '\n', encoding='utf-8')
    print(f'facts={len(rows)} getters={len(targets)} output_lines={len(p.stdout.splitlines())} -> {out}, {rep}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
