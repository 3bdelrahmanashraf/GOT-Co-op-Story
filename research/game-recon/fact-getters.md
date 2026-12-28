# Fact getter thunks (build 1053.3.0612.1334)

Extracted from the read-only runtime descriptor dump (`fact_value_probe.cpp`)
and disassembled with project-local rizin. Addresses are preferred VAs
(image base `0x140000000`).

| # | Fact | Getter VA | First instructions |
| --- | --- | --- | --- |
| 000 | `LOCAL_HERO` | `0x140BF8AC0` | `movaps xmm0, xmmword [0x1434d92c0]; mov rax, rdx; movups xmmword [rdx], xmm0` |
| 001 | `LOCAL_HERO_POS` | `0x14095F3D0` | `mov rax, qword [0x141edc048]; ret; int3` |
| 002 | `CURRENT_WORLD` | `0x140BFBA10` | `mov eax, dword [0x141802448]; ret; int3` |
| 003 | `TIME_OF_DAY` | `0x140BF6170` | `cmp dword [0x141802448], 0x01; setbe al; ret` |
| 004 | `IS_DAY` | `0x140BF6590` | `mov eax, dword [0x141802448]; add eax, 0xfffffffe; cmp eax, 0x01` |
| 005 | `IS_NIGHT` | `0x140BF6500` | `movzx eax, byte [0x1434d9200]; ret; int3` |
| 006 | `IS_NETWORK_HOST` | `0x140BF64F0` | `movzx eax, byte [0x1434d9201]; ret; int3` |
| 007 | `IS_NETWORK_CLIENT` | `0x140BF6BD0` | `movzx eax, byte [0x1434d9203]; ret; int3` |
| 008 | `UNSTABLE_MODE` | `0x140BF6C00` | `cmp dword [0x14148660c], 0x00; setz al; ret` |
| 009 | `JAPANESE_LIPSYNC` | `0x140BF69C0` | `movzx eax, byte [0x1434d9202]; ret; int3` |
| 010 | `legends_mode` | `0x140BF7470` | `mov eax, dword [0x14180244c]; ret; int3` |
| 011 | `LEGENDS_AVAILABILITY_STATE` | `0x140BF60F0` | `movzx eax, byte [0x1434d9204]; ret; int3` |
| 012 | `COMBAT_ALLOWED` | `0x140BF6FF0` | `mov eax, dword [0x141802450]; ret; int3` |
| 013 | `SINGLE_PLAYER_DIFFICULTY` | `0x140BF73A0` | `mov eax, dword [0x141802454]; ret; int3` |
| 014 | `LEGENDS_MODE_DIFFICULTY` | `0x140BF7440` | `mov eax, dword [0x1434d9208]; ret; int3` |
| 015 | `LEGENDS_ARENA_LOCAL` | `0x140BF6440` | `movzx eax, byte [0x1434d9205]; ret; int3` |
| 016 | `LEGENDS_CUSTOM_MODE_ENABLED` | `0x140956560` | `0x140956560 lea rcx, qword [0x141ce0090]; jmp 0x140518090; int3` |
| 017 | `NEW_GAME_PLUS_ACTIVE` | `0x140955B10` | `movzx eax, byte [0x14347a344]; ret; int3` |
| 018 | `HERO_HORSE_IS_LOANER` | `0x140965DD0` | `mov rax, qword [0x141ce2860]; ret; int3` |
| 019 | `HERO_HORSE_NAME` | `0x140965DE0` | `mov rax, qword [0x141ce2868]; ret; int3` |
| 020 | `FIRST_HERO_HORSE_NAME` | `0x14095F1E0` | `0x14095f1e0 lea rcx, qword [0x141ce0090]; jmp 0x14051efb0; int3` |
| 021 | `HERO_HORSE_TYPE` | `0x140988320` | `sub rsp, 0x28; mov rcx, qword [0x1434d67a0]; test rcx, rcx` |
| 022 | `CLAIMED_HORSE_NAME` | `0x140987BE0` | `sub rsp, 0x28; mov rcx, qword [0x1434d67a0]; test rcx, rcx` |
| 023 | `CLAIMED_HORSE_TYPE` | `0x140987540` | `0x140987540 mov rcx, qword [0x1434d67a0]; 0x140987547 test rcx, rcx; jnz 0x1406871d0` |
| 024 | `HERO_IS_MOUNTED` | `0x140987510` | `sub rsp, 0x28; mov rcx, qword [0x1434d67a0]; test rcx, rcx` |
| 033 | `IS_REACTING_TO_RANGED_THREAT` | `0x140987380` | `push rbx; sub rsp, 0x40; mov rax, qword [0x141986ef0]` |
| 067 | `TARGET_MOUNTED` | `0x140BF8110` | `mov rdx, qword [rcx+0x98]; mov r9b, 0x01; mov ecx, dword [rcx+0xa0]` |
| 068 | `TARGET_GADGETS_AVAILABLE` | `0x140BF8130` | `mov rdx, qword [rcx+0xb0]; mov r9b, 0x01; mov ecx, dword [rcx+0xb8]` |
| 083 | `FAIL_ON_DETECT_ACTIVE` | `0x140BF8750` | `mov rdx, qword [rcx+0xe0]; mov r9b, 0x01; mov ecx, dword [rcx+0xe8]` |
| 087 | `LAST_HOSTILE_DAMAGE_STEP` | `0x140BF8410` | `mov rdx, qword [rcx+0xf8]; mov r9b, 0x01; mov ecx, dword [rcx+0x100]` |
| 096 | `HEALTH_STATE` | `0x140BF80D0` | `mov rdx, qword [rcx+0x68]; mov r9b, 0x01; mov ecx, dword [rcx+0x70]` |
| 097 | `GADGETS_AVAILABLE` | `0x140BF80F0` | `mov rdx, qword [rcx+0x80]; mov r9b, 0x01; mov ecx, dword [rcx+0x88]` |
| 098 | `GADGETS_EQUIPPED` | `0x140BF81F0` | `mov rdx, qword [rcx+0xc8]; mov r9b, 0x01; mov ecx, dword [rcx+0xd0]` |
| 149 | `PLAY_COUNT` | `0x140BF6260` | `cmp dword [rcx+0x78], 0x00; setle al; ret` |
| 154 | `SQUAD_CONV_KEY` | `0x140C2C270` | `mov qword [rsp+0x08], rbx; mov qword [rsp+0x10], rbp; mov qword [rsp+0x18], rsi` |
| 159 | `REATTACH_PENALTY` | `0x140BF6CE0` | `mov rax, qword [rcx+0x28]; mov eax, dword [rax+0xb0]; ret` |
| 160 | `START_PLANT_FLAG_ALLOWED` | `0x140BF6CD0` | `mov rax, qword [rcx+0x28]; mov eax, dword [rax+0xb4]; ret` |
| 161 | `END_PLANT_FLAG_ALLOWED` | `0x140BFB9D0` | `mov rax, qword [rcx+0x28]; mov eax, dword [rax+0x120]; ret` |
| 162 | `FORCE_ALLOW_JUMP` | `0x140BF5DA0` | `mov rax, qword [rcx+0x28]; movzx eax, byte [rax+0x124]; ret` |
| 163 | `HIDE_DESCENT_INTERACT` | `0x140547870` | `push rbx; sub rsp, 0x20; mov rbx, rdx` |
| 164 | `name` | `0x1404EEBF0` | `movzx eax, byte [rcx+0x60]; ret; int3` |
| 165 | `IS_ONLINE` | `0x14053F380` | `movzx eax, byte [rcx+0x61]; ret; int3` |
| 166 | `IS_PLAYING_CURRENT_TITLE` | `0x14053F340` | `movsxd rdx, dword [0x143482130]; lea rax, qword [0x1434820e0]; lea rdx, qword [rax+rdx*8]` |
| 167 | `IS_IN_CURRENT_GAME` | `0x140BFB730` | `mov eax, dword [rcx+0x64]; mov dword [rdx], eax; mov rax, rdx` |
| 169 | `Animation` | `0x140BFB590` | `0x140bfb590 mov rcx, qword [rcx+0x78]; 0x140bfb594 test rcx, rcx; jnz 0x140985050` |
