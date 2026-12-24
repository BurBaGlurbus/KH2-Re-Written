# T1263 appendix: every story flag and world flag

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Made by `story_census --flag-table` on the validated install, joined with the
private field runs (`field`). No developer names: flags by id.

- `step`: the census line (hop) of the story walk that first sets the flag; 0 is New Game; `-` the walk never sets it.
- `setters`: every setter the data and the exe have. `entry:<area> <group> <program> <signal>` an area entry fired by that signal;
  `load:` an area program's op 0x19; `op12<f` / `op7<f` flag f's script sets / clears it; `link n of [...]` the 00progress
  count rule; `obj:`/`msn:`/`ard:` a script's trap 0:14 (story) or 0:19 (world); `exe:` the exe's own rule; `trigger f` a
  world event queued by story flag f.
- `field`: `fired` a field run fired it as an entry flag; `step <run>` a run of its census step fired that hop.

## Story flags

| id | world | step | setters | field |
| --- | --- | --- | --- | --- |
| 0x0800 | tt | 0 | op12<0x0815 |  |
| 0x0801 | tt | - |  |  |
| 0x0802 | tt | - |  |  |
| 0x0803 | tt | - |  |  |
| 0x0804 | tt | - |  |  |
| 0x0805 | tt | - |  |  |
| 0x0806 | tt | - |  |  |
| 0x0807 | tt | - |  |  |
| 0x0808 | tt | - |  |  |
| 0x0809 | tt | - |  |  |
| 0x080a | tt | - |  |  |
| 0x080b | tt | - |  |  |
| 0x080c | tt | - |  |  |
| 0x080d | tt | - |  |  |
| 0x080e | tt | - |  |  |
| 0x080f | tt | - |  |  |
| 0x0810 | tt | - |  |  |
| 0x0811 | tt | - |  |  |
| 0x0812 | tt | - |  |  |
| 0x0813 | tt | - |  |  |
| 0x0814 | tt | 0 | op12<0x0800 |  |
| 0x0815 | tt | 0 | op12<0x0800 |  |
| 0x0816 | tt | 1 | op12<0x0817; entry:tt01 evt 52 0x0 |  |
| 0x0817 | tt | 1 | op12<0x0816 |  |
| 0x0818 | tt | 2 | entry:tt01 evt 56 0x0 |  |
| 0x0819 | tt | 3 | entry:tt02 evt 63 0x0 |  |
| 0x081a | tt | 4 | entry:tt07 evt 106 0x0 |  |
| 0x081b | tt | 5 | entry:tt07 evt 95 0xf; entry:tt07 evt 95 0x26 |  |
| 0x081c | tt | - | entry:tt07 evt 3 0x0 |  |
| 0x081d | tt | 6 | entry:tt07 evt 97 0xf; entry:tt07 evt 97 0x26 |  |
| 0x081e | tt | 14 | entry:tt07 evt 4 0x0 |  |
| 0x081f | tt | 7 | entry:tt07 evt 99 0xf; entry:tt07 evt 99 0x26 |  |
| 0x0820 | tt | 8 | entry:tt04 evt 81 0x0 |  |
| 0x0821 | tt | 9 | entry:tt04 evt 76 0xb; entry:tt04 evt 76 0xa; entry:tt04 evt 76 0x9 |  |
| 0x0822 | tt | 11 | entry:tt04 evt 77 0xf; entry:tt04 evt 77 0x26 |  |
| 0x0823 | tt | 12 | entry:tt04 evt 78 0xf; entry:tt04 evt 78 0x7 | yes |
| 0x0824 | tt | 13 | entry:tt13 evt 126 0x0 |  |
| 0x0825 | tt | 17 | entry:tt14 evt 1 0x9 |  |
| 0x0826 | tt | 18 | entry:tt14 evt 127 0xf |  |
| 0x0827 | tt | 19 | entry:tt14 evt 128 0xf |  |
| 0x0828 | tt | 20 | entry:tt02 evt 64 0x0 |  |
| 0x0829 | tt | 21 | entry:tt03 evt 74 0x0 |  |
| 0x082a | tt | 22 | op12<0x082b; entry:tt21 evt 138 0x0 |  |
| 0x082b | tt | 22 | op12<0x082a |  |
| 0x082c | tt | 23 | op12<0x082d; entry:tt01 evt 53 0x0 |  |
| 0x082d | tt | 23 | op12<0x082c |  |
| 0x082e | tt | 24 | op12<0x082f; entry:tt01 evt 57 0x0 |  |
| 0x082f | tt | 24 | op12<0x082e |  |
| 0x0830 | tt | 25 | entry:tt03 evt 75 0x0 |  |
| 0x0831 | tt | 26 | entry:tt02 evt 65 0x0 |  |
| 0x0832 | tt | 27 | entry:tt02 evt 2 0xf; entry:tt02 evt 2 0x26 |  |
| 0x0833 | tt | 28 | entry:tt03 evt 1 0x0 |  |
| 0x0834 | tt | 29 | entry:tt06 evt 1 0x0 |  |
| 0x0835 | tt | 47 | entry:tt08 evt 109 0x0; entry:tt08 evt 110 0x0; entry:tt08 evt 111 0x0 |  |
| 0x0836 | tt | 48 | entry:tt08 evt 1 0x0 |  |
| 0x0837 | tt | 49 | entry:tt09 evt 1 0x0 |  |
| 0x0838 | tt | 50 | entry:tt08 evt 112 0x0 |  |
| 0x0839 | tt | 51 | op12<0x083a; entry:tt21 evt 139 0x0 |  |
| 0x083a | tt | 51 | op12<0x0839 |  |
| 0x083b | tt | 52 | op12<0x083c; entry:tt21 evt 140 0x0 |  |
| 0x083c | tt | 52 | op12<0x083b |  |
| 0x083d | tt | 53 | op12<0x083e; entry:tt21 evt 141 0x0 |  |
| 0x083e | tt | 53 | op12<0x083d |  |
| 0x083f | tt | 54 | entry:tt23 evt 146 0x0 |  |
| 0x0840 | tt | 55 | entry:tt01 evt 58 0x0 |  |
| 0x0841 | tt | 56 | entry:tt02 evt 66 0x0 |  |
| 0x0842 | tt | 57 | entry:tt06 evt 2 0x0 |  |
| 0x0843 | tt | 58 | entry:tt07 evt 1 0x0 |  |
| 0x0844 | tt | 59 | entry:tt13 evt 1 0x0 |  |
| 0x0845 | tt | 60 | entry:tt04 evt 82 0x0 |  |
| 0x0846 | tt | 61 | entry:tt04 evt 79 0xf |  |
| 0x0847 | tt | 62 | entry:tt32 evt 156 0x0 |  |
| 0x0848 | tt | 63 | entry:tt32 evt 1 0x4c |  |
| 0x0849 | tt | 64 | entry:tt32 evt 154 0xf |  |
| 0x084a | tt | 65 | entry:tt32 evt 155 0xf; entry:tt32 evt 155 0x26 |  |
| 0x084b | tt | 66 | entry:tt34 evt 1 0x0 |  |
| 0x084c | tt | 67 | entry:tt34 evt 157 0x10 | yes |
| 0x084d | tt | 68 | entry:tt00 evt 51 0x0 |  |
| 0x084e | tt | 69 | entry:tt04 evt 83 0x0 |  |
| 0x084f | tt | 70 | entry:tt02 evt 67 0x0 |  |
| 0x0850 | tt | 73 | op12<0x0851; entry:tt21 evt 142 0x0 |  |
| 0x0851 | tt | 73 | op12<0x0850 |  |
| 0x0852 | tt | 74 | op12<0x0853; entry:tt01 evt 54 0x0 |  |
| 0x0853 | tt | 74 | op12<0x0852 |  |
| 0x0854 | tt | 75 | op12<0x0855; entry:tt01 evt 59 0x0 |  |
| 0x0855 | tt | 75 | op12<0x0854 |  |
| 0x0856 | tt | 76 | entry:tt03 evt 2 0x0 |  |
| 0x0857 | tt | 77 | entry:tt05 evt 1 0x0 |  |
| 0x0858 | tt | 78 | entry:tt05 evt 2 0x9 |  |
| 0x0859 | tt | 79 | op7<0x085a; entry:tt05 evt 3 0x9 |  |
| 0x085a | tt | 80 | op7<0x0859; entry:tt05 evt 84 0x8 |  |
| 0x085b | tt | - | entry:tt05 evt 84 0x7 |  |
| 0x085c | tt | - | op7<0x085d; entry:tt05 evt 4 0x9 |  |
| 0x085d | tt | - | op7<0x085c; entry:tt05 evt 85 0x8 |  |
| 0x085e | tt | - | entry:tt05 evt 85 0x7 |  |
| 0x085f | tt | - | entry:tt05 evt 86 0x7 |  |
| 0x0860 | tt | - | entry:tt05 evt 87 0x10 |  |
| 0x0861 | tt | - | entry:tt05 evt 5 0x9 |  |
| 0x0862 | tt | - | entry:tt05 evt 88 0x7; entry:tt05 evt 88 0x8 |  |
| 0x0863 | tt | - | entry:tt08 evt 113 0x0 |  |
| 0x0864 | tt | - | entry:tt08 evt 114 0x0 |  |
| 0x0865 | tt | - | op12<0x0866; entry:tt21 evt 143 0x0 |  |
| 0x0866 | tt | - | op12<0x0865 |  |
| 0x0867 | tt | - | op12<0x0868; entry:tt01 evt 60 0x0 |  |
| 0x0868 | tt | - | op12<0x0867 |  |
| 0x0869 | tt | 94 | op12<0x086a; entry:tt02 evt 68 0x0 |  |
| 0x086a | tt | 94 | op12<0x0869 |  |
| 0x086b | tt | 95 | entry:tt09 evt 12 0x0 |  |
| 0x086c | tt | 96 | entry:tt24 evt 148 0x0 |  |
| 0x086d | tt | 97 | entry:tt11 evt 123 0x0 | yes |
| 0x086e | tt | 109 | op7<0x08e4; entry:tt12 evt 125 0x7 | yes |
| 0x086f | tt | 101 | op7<0x08e5; entry:tt10 evt 120 0x7 | yes |
| 0x0870 | tt | 104 | op7<0x08e6; entry:tt36 evt 159 0x7 | yes |
| 0x0871 | tt | 107 | op7<0x08e7; entry:tt10 evt 121 0x7 | yes |
| 0x0872 | tt | 110 | entry:tt10 evt 122 0x0 | yes |
| 0x0873 | tt | 111 | entry:tt12 evt 1 0x0 | yes |
| 0x0874 | tt | 112 | entry:tt11 evt 124 0x0 | yes |
| 0x0875 | tt | 113 | entry:tt08 evt 115 0x0 | yes |
| 0x0876 | tt | 114 | entry:tt14 evt 2 0x0 | yes |
| 0x0877 | tt | 115 | entry:tt18 evt 132 0x0 | yes |
| 0x0878 | tt | 116 | entry:tt14 evt 130 0x0 | yes |
| 0x0879 | tt | 117 | entry:tt02 evt 69 0x0 | yes |
| 0x087a | tt | 118 | entry:tt08 evt 2 0x0 | yes |
| 0x087b | tt | 119 | op12<0x087c; entry:tt16 evt 131 0x0 | yes |
| 0x087c | tt | 119 | op12<0x087b | yes |
| 0x087d | tt | 120 | op12<0x087e; entry:tt01 evt 55 0x0 | yes |
| 0x087e | tt | 120 | op12<0x087d | yes |
| 0x087f | tt | 123 | entry:tt01 evt 61 0x0 | yes |
| 0x0880 | tt | 124 | entry:tt02 evt 70 0x0 | yes |
| 0x0881 | tt | 125 | entry:tt03 evt 3 0x0 | yes |
| 0x0882 | tt | 126 | entry:tt03 evt 73 0xf; entry:tt03 evt 73 0x7 | yes |
| 0x0883 | tt | 127 | entry:tt03 evt 4 0x1; entry:tt03 evt 4 0x1; entry:tt03 evt 4 0x1 |  |
| 0x0884 | tt | 128 | entry:tt14 evt 3 0x0 | yes |
| 0x0885 | tt | 129 | entry:tt18 evt 1 0x0 | yes |
| 0x0886 | tt | 131 | entry:tt18 evt 133 0x0 | yes |
| 0x0887 | tt | 132 | entry:tt17 evt 1 0x0 | yes |
| 0x0888 | tt | 133 | entry:tt21 evt 1 0x0 | yes |
| 0x0889 | tt | 136 | entry:tt21 evt 144 0x0 | yes |
| 0x088a | tt | 137 | entry:tt19 evt 1 0x0 | yes |
| 0x088b | tt | 138 | entry:tt19 evt 134 0x7 | yes |
| 0x088c | tt | 140 | entry:tt19 evt 135 0x0 | yes |
| 0x088d | tt | 142 | entry:tt19 evt 136 0x0 | yes |
| 0x088e | tt | 143 | entry:tt19 evt 2 0x1 |  |
| 0x088f | tt | 144 | entry:tt22 evt 1 0x0 | yes |
| 0x0890 | tt | 145 | entry:tt23 evt 1 0x0 | yes |
| 0x0891 | tt | 146 | op12<0x0892; entry:tt23 evt 2 0x0 | yes |
| 0x0892 | tt | 146 | op12<0x0891 | yes |
| 0x0893 | tt | 147 | op12<0x0894; entry:tt09 evt 117 0x0 | yes |
| 0x0894 | tt | 147 | op12<0x0893 | yes |
| 0x0895 | tt | 148 | op12<0x0896; entry:tt23 evt 147 0x0 | yes |
| 0x0896 | tt | 148 | op12<0x0895 | yes |
| 0x0897 | tt | - |  |  |
| 0x0898 | tt | 150 | entry:tt03 evt 5 0x0 | yes |
| 0x0899 | tt | 151 | entry:tt02 evt 1 0x0 | yes |
| 0x089a | tt | 153 | entry:tt08 evt 3 0x0 | yes |
| 0x089b | tt | 154 | entry:tt08 evt 108 0xf |  |
| 0x089c | tt | 155 | entry:tt09 evt 118 0x0 | yes |
| 0x089d | tt | 156 | entry:tt09 evt 3 0x0 | yes |
| 0x089e | tt | 157 | entry:tt09 evt 4 0x9 |  |
| 0x089f | tt | 158 | op12<0x08a0; entry:tt35 evt 158 0x0 | yes |
| 0x08a0 | tt | 158 | op12<0x089f | yes |
| 0x08a1 | tt | 160 | op12<0x08a2; entry:tt25 evt 150 0x0 | yes |
| 0x08a2 | tt | 160 | op12<0x08a1 | yes |
| 0x08a3 | tt | 161 | entry:tt25 evt 1 0x9 | yes |
| 0x08a4 | tt | 162 | entry:tt25 evt 149 0xf; entry:tt25 evt 149 0x7 | yes |
| 0x08a5 | tt | 164 | entry:tt29 evt 152 0x7 | yes |
| 0x08a6 | tt | 167 | entry:tt30 evt 153 0x7 | yes |
| 0x08a7 | tt | 169 | entry:tt27 evt 1 0x0 | yes |
| 0x08a8 | tt | 170 | entry:tt27 evt 2 0x9 |  |
| 0x08a9 | tt | 172 | entry:tt28 evt 1 0x0 | yes |
| 0x08aa | tt | 173 | entry:tt28 evt 2 0x9 |  |
| 0x08ab | tt | 176 | entry:tt27 evt 4 0x0 | yes |
| 0x08ac | tt | 177 | op12<0x08ad; entry:tt28 evt 151 0x0 | yes |
| 0x08ad | tt | 177 | op12<0x08ac | yes |
| 0x08ae | tt | 686 | entry:tt02 evt 71 0x0 |  |
| 0x08af | tt | 682 | op12<0x08ec; link 1 of [1:0x3834 1:0x1c1c] |  |
| 0x08b0 | tt | 712 | op12<0x08b1; entry:tt07 evt 107 0x0 |  |
| 0x08b1 | tt | 712 | op12<0x08b0 |  |
| 0x08b2 | tt | - |  |  |
| 0x08b3 | tt | 722 | entry:tt04 evt 1 0x0 |  |
| 0x08b4 | tt | 723 | entry:tt04 evt 80 0x7 | yes |
| 0x08b5 | tt | - |  |  |
| 0x08b6 | tt | - | entry:tt08 evt 4 0x0 |  |
| 0x08b7 | tt | - | entry:tt02 evt 72 0x0 |  |
| 0x08b8 | tt | - | op12<0x08b9; entry:tt08 evt 116 0x0 |  |
| 0x08b9 | tt | - | op12<0x08b8 |  |
| 0x08ba | tt | 774 | op12<0x08ee; entry:tt09 evt 119 0x0 |  |
| 0x08bb | tt | 773 | op12<0x08ed |  |
| 0x08bc | tt | 775 | entry:tt14 evt 5 0x0 |  |
| 0x08bd | tt | 777 | entry:tt14 evt 8 0x0 | yes |
| 0x08be | tt | - |  |  |
| 0x08bf | tt | 778 | entry:tt15 evt 1 0x0 |  |
| 0x08c0 | tt | 779 | entry:tt21 evt 2 0x0 |  |
| 0x08c1 | tt | 780 | entry:tt21 evt 3 0x9 |  |
| 0x08c2 | tt | 781 | entry:tt21 evt 4 0x9 |  |
| 0x08c3 | tt | 782 | entry:tt21 evt 145 0x0 |  |
| 0x08c4 | tt | - |  |  |
| 0x08c5 | tt | - |  |  |
| 0x08c6 | tt | 785 | op12<0x08fe |  |
| 0x08c7 | tt | 786 | entry:tt40 evt 1 0x0 |  |
| 0x08c8 | tt | 787 | entry:tt40 evt 160 0x7 | yes |
| 0x08c9 | tt | 788 | entry:tt40 evt 161 0x7 | yes |
| 0x08ca | tt | 789 | op12<0x08cb; entry:tt40 evt 2 0x0 |  |
| 0x08cb | tt | 789 | op12<0x08ca |  |
| 0x08cc | tt | 139 | entry:tt20 evt 137 0x10 | yes |
| 0x08cd | tt | 685 | entry:tt40 evt 162 0x0 |  |
| 0x08ce | tt | 138 | op12<0x088b; load:tt20 btl 137 | yes |
| 0x08cf | tt | 139 | op12<0x08cc | yes |
| 0x08d0 | tt | 146 | op12<0x0891; load:tt08 btl 108; load:tt25 btl 149; load:tt29 btl 152; load:tt30 btl 153 | yes |
| 0x08d1 | tt | 173 | op12<0x08aa; load:tt04 btl 80; load:tt14 btl 166; load:tt40 btl 160; load:tt40 btl 161; load:tt41 btl 186 |  |
| 0x08d2 | tt | 31 | entry:tt06 evt 91 0x7; entry:tt06 evt 91 0x7; entry:tt06 evt 91 0x7 |  |
| 0x08d3 | tt | 33 | entry:tt06 evt 89 0x7; entry:tt06 evt 89 0x7; entry:tt06 evt 89 0x7 |  |
| 0x08d4 | tt | - | obj:M_EX350_12 0:14 |  |
| 0x08d5 | tt | 43 | entry:tt07 evt 102 0x7; entry:tt07 evt 102 0x7; entry:tt07 evt 102 0x7 |  |
| 0x08d6 | tt | - |  |  |
| 0x08d7 | tt | - | obj:M_EX350_08 0:14 |  |
| 0x08d8 | tt | 47 | entry:tt07 evt 100 0x7; entry:tt07 evt 100 0x7; entry:tt07 evt 100 0x7 |  |
| 0x08d9 | tt | 45 | entry:tt07 evt 101 0x7; entry:tt07 evt 101 0x7; entry:tt07 evt 101 0x7 |  |
| 0x08da | tt | 35 | entry:tt06 evt 90 0x7; entry:tt06 evt 90 0x7; entry:tt06 evt 90 0x7 |  |
| 0x08db | tt | 1 | op12<0x0817; load:tt02 btl 2; load:tt03 btl 180; load:tt03 btl 73; load:tt04 btl 76; load:tt04 btl 77; load:tt04 btl 78; load:tt04 btl 79; load:tt04 btl 181; load:tt05 btl 85; load:tt05 btl 86; load:tt05 btl 189; load:tt05 btl 87; load:tt05 btl 88; load:tt05 btl 84; load:tt06 btl 192; load:tt06 btl 90; load:tt06 btl 191; load:tt06 btl 89; load:tt06 btl 91; load:tt06 btl 190; load:tt07 btl 100; load:tt07 btl 95; load:tt07 btl 97; load:tt07 btl 198; load:tt07 btl 99; load:tt07 btl 196; load:tt07 btl 197; load:tt07 btl 102; load:tt07 btl 101; load:tt10 btl 120; load:tt10 btl 121; load:tt12 btl 125; load:tt14 btl 127; load:tt14 btl 128; load:tt19 btl 134; load:tt32 btl 154; load:tt32 btl 155; load:tt34 btl 157; load:tt36 btl 159 |  |
| 0x08dc | tt | - | entry:tt20 evt 213 0x10 |  |
| 0x08dd | tt | - | msn:TT06_BAGGAGE_01 0:14; msn:TT06_BAGGAGE_02 0:14; msn:TT06_LETTER_01 0:14; msn:TT06_LETTER_02 0:14; msn:TT06_PERFORM_01 0:14; msn:TT06_PERFORM_02 0:14; msn:TT06_WORK_BAGGAGE 0:14; msn:TT06_WORK_LETTER 0:14; msn:TT06_WORK_PERFORM 0:14; msn:TT07_CLEAN_01 0:14; msn:TT07_CLEAN_02 0:14; msn:TT07_POSTER_01 0:14; msn:TT07_POSTER_02 0:14; msn:TT07_WORK_CLEAN 0:14; msn:TT07_WORK_POSTER 0:14; msn:TT07_WORK_WORM 0:14; msn:TT07_WORM_01 0:14; msn:TT07_WORM_02 0:14 |  |
| 0x08de | tt | 175 | entry:tt28 evt 228 0x0 | yes |
| 0x08df | tt | - | msn:TT06_BAGGAGE_01 0:14; msn:TT06_BAGGAGE_02 0:14; msn:TT06_LETTER_01 0:14; msn:TT06_LETTER_02 0:14; msn:TT06_PERFORM_01 0:14; msn:TT06_PERFORM_02 0:14; msn:TT06_WORK_BAGGAGE 0:14; msn:TT06_WORK_LETTER 0:14; msn:TT06_WORK_PERFORM 0:14; msn:TT07_CLEAN_01 0:14; msn:TT07_CLEAN_02 0:14; msn:TT07_POSTER_01 0:14; msn:TT07_POSTER_02 0:14; msn:TT07_WORK_CLEAN 0:14; msn:TT07_WORK_POSTER 0:14; msn:TT07_WORK_WORM 0:14; msn:TT07_WORM_01 0:14; msn:TT07_WORM_02 0:14 |  |
| 0x08e0 | tt | - | msn:TT06_BAGGAGE_01 0:14; msn:TT06_BAGGAGE_02 0:14; msn:TT06_LETTER_01 0:14; msn:TT06_LETTER_02 0:14; msn:TT06_PERFORM_01 0:14; msn:TT06_PERFORM_02 0:14; msn:TT06_WORK_BAGGAGE 0:14; msn:TT06_WORK_LETTER 0:14; msn:TT06_WORK_PERFORM 0:14; msn:TT07_CLEAN_01 0:14; msn:TT07_CLEAN_02 0:14; msn:TT07_POSTER_01 0:14; msn:TT07_POSTER_02 0:14; msn:TT07_WORK_CLEAN 0:14; msn:TT07_WORK_POSTER 0:14; msn:TT07_WORK_WORM 0:14; msn:TT07_WORM_01 0:14; msn:TT07_WORM_02 0:14 |  |
| 0x08e1 | tt | - | msn:TT06_BAGGAGE_01 0:14; msn:TT06_BAGGAGE_02 0:14; msn:TT06_LETTER_01 0:14; msn:TT06_LETTER_02 0:14; msn:TT06_PERFORM_01 0:14; msn:TT06_PERFORM_02 0:14; msn:TT06_WORK_BAGGAGE 0:14; msn:TT06_WORK_LETTER 0:14; msn:TT06_WORK_PERFORM 0:14; msn:TT07_CLEAN_01 0:14; msn:TT07_CLEAN_02 0:14; msn:TT07_POSTER_01 0:14; msn:TT07_POSTER_02 0:14; msn:TT07_WORK_CLEAN 0:14; msn:TT07_WORK_POSTER 0:14; msn:TT07_WORK_WORM 0:14; msn:TT07_WORM_01 0:14; msn:TT07_WORM_02 0:14 |  |
| 0x08e2 | tt | - | msn:TT06_BAGGAGE_01 0:14; msn:TT06_BAGGAGE_02 0:14; msn:TT06_LETTER_01 0:14; msn:TT06_LETTER_02 0:14; msn:TT06_PERFORM_01 0:14; msn:TT06_PERFORM_02 0:14; msn:TT06_WORK_BAGGAGE 0:14; msn:TT06_WORK_LETTER 0:14; msn:TT06_WORK_PERFORM 0:14; msn:TT07_CLEAN_01 0:14; msn:TT07_CLEAN_02 0:14; msn:TT07_POSTER_01 0:14; msn:TT07_POSTER_02 0:14; msn:TT07_WORK_CLEAN 0:14; msn:TT07_WORK_POSTER 0:14; msn:TT07_WORK_WORM 0:14; msn:TT07_WORM_01 0:14; msn:TT07_WORM_02 0:14 |  |
| 0x08e3 | tt | 712 | op12<0x08b0 |  |
| 0x08e4 | tt | - | op7<0x086e; entry:tt12 evt 125 0xf | yes |
| 0x08e5 | tt | - | op7<0x086f; entry:tt10 evt 120 0xf |  |
| 0x08e6 | tt | - | op7<0x0870; entry:tt36 evt 159 0xf |  |
| 0x08e7 | tt | - | op7<0x0871; entry:tt10 evt 121 0xf |  |
| 0x08e8 | tt | - |  |  |
| 0x08e9 | tt | - |  |  |
| 0x08ea | tt | - |  |  |
| 0x08eb | tt | 149 | entry:tt14 evt 18 0x1 |  |
| 0x08ec | tt | 682 | op12<0x08af |  |
| 0x08ed | tt | 773 | op12<0x08bb; op12<0x4800 |  |
| 0x08ee | tt | 774 | op12<0x08ba |  |
| 0x08ef | tt | - | entry:tt04 evt 22 0x9; entry:tt04 evt 3 0x9; entry:tt04 evt 20 0x9 |  |
| 0x08f0 | tt | - | entry:tt04 evt 22 0xa; entry:tt04 evt 20 0xa |  |
| 0x08f1 | tt | - | entry:tt04 evt 22 0xb |  |
| 0x08f2 | tt | - | op7<0x08f3; op12<0x4846; entry:tt21 evt 16 0x9 |  |
| 0x08f3 | tt | 792 | op7<0x08f2; op12<0x4847; entry:tt21 evt 15 0x9 |  |
| 0x08f4 | tt | 726 | op12<0x109c | yes |
| 0x08f5 | tt | - | obj:M_EX350_07 0:14 |  |
| 0x08f6 | tt | 152 | entry:tt04 evt 18 0x0 | yes |
| 0x08f7 | tt | 477 | op12<0x102b |  |
| 0x08f8 | tt | 16 | entry:tt14 evt 1 0x0 |  |
| 0x08f9 | tt | 165 | entry:tt29 evt 2 0x1 |  |
| 0x08fa | tt | 168 | entry:tt30 evt 2 0x1 |  |
| 0x08fb | tt | 783 | op7<0x08fd; entry:tt21 evt 12 0x9 |  |
| 0x08fc | tt | - | op7<0x08fe; entry:tt21 evt 13 0x9 |  |
| 0x08fd | tt | 784 | op7<0x08fb; op7<0x08fe; entry:tt21 evt 11 0x9 |  |
| 0x08fe | tt | 785 | op7<0x08fc; entry:tt19 evt 3 0x0; entry:tt21 evt 14 0x9 |  |
| 0x08ff | tt | 105 | entry:tt36 evt 2 0x1 |  |
| 0x0c00 | di | 0 | op12<0x0800 |  |
| 0x0c01 | di | - |  |  |
| 0x1000 | hb | 177 | op12<0x08ac; op12<0x105c | yes |
| 0x1001 | hb | 178 | op12<0x105d; entry:hb00 evt 1 0x0 |  |
| 0x1002 | hb | 179 | entry:hb10 evt 1 0x0 |  |
| 0x1003 | hb | 180 | entry:hb10 evt 22 0x9 |  |
| 0x1004 | hb | 181 | entry:hb09 evt 1 0x0 |  |
| 0x1005 | hb | - |  |  |
| 0x1006 | hb | 183 | entry:hb13 evt 1 0x0 |  |
| 0x1007 | hb | 184 | entry:hb08 evt 1 0x0 |  |
| 0x1008 | hb | - |  |  |
| 0x1009 | hb | 397 | op12<0x08b8; op12<0x1074 |  |
| 0x100a | hb | 398 | op12<0x1075; entry:hb10 evt 2 0x0 | yes |
| 0x100b | hb | 399 | entry:hb10 evt 16 0x9 | yes |
| 0x100c | hb | - | entry:hb10 evt 16 0xa |  |
| 0x100d | hb | 401 | entry:hb13 evt 2 0x0 | yes |
| 0x100e | hb | 404 | entry:hb08 evt 2 0x0 | yes |
| 0x100f | hb | 405 | entry:hb06 evt 1 0x0 | yes |
| 0x1010 | hb | 406 | entry:hb11 evt 1 0x0 | yes |
| 0x1011 | hb | 407 | entry:hb05 evt 1 0x0 | yes |
| 0x1012 | hb | 408 | entry:hb05 evt 2 0x9 |  |
| 0x1013 | hb | 416 | op12<0x4407 | yes |
| 0x1014 | hb | 417 | entry:hb05 evt 4 0x0 | yes |
| 0x1015 | hb | 418 | entry:hb05 evt 5 0x0 | yes |
| 0x1016 | hb | 419 | entry:hb05 evt 6 0x9 |  |
| 0x1017 | hb | 421 | entry:hb05 evt 69 0x0 | yes |
| 0x1018 | hb | 441 | op12<0x4413 |  |
| 0x1019 | hb | 442 | entry:hb05 evt 8 0x0 |  |
| 0x101a | hb | 443 | entry:hb05 evt 9 0x9 |  |
| 0x101b | hb | - |  |  |
| 0x101c | hb | 448 | entry:hb11 evt 2 0x0 | yes |
| 0x101d | hb | - |  |  |
| 0x101e | hb | 451 | entry:hb06 evt 2 0x0 | yes |
| 0x101f | hb | 452 | entry:hb18 evt 1 0x0 | yes |
| 0x1020 | hb | - |  |  |
| 0x1021 | hb | 454 | entry:hb19 evt 3 0x0 | yes |
| 0x1022 | hb | 462 | entry:hb19 evt 4 0x1 |  |
| 0x1023 | hb | 465 | entry:hb04 evt 1 0x0 | yes |
| 0x1024 | hb | - |  |  |
| 0x1025 | hb | - |  |  |
| 0x1026 | hb | 471 | entry:hb03 evt 1 0x0 | yes |
| 0x1027 | hb | 472 | entry:hb02 evt 1 0x0 | yes |
| 0x1028 | hb | 473 | entry:hb15 evt 1 0x0 | yes |
| 0x1029 | hb | 474 | entry:hb02 evt 2 0x0 | yes |
| 0x102a | hb | - |  |  |
| 0x102b | hb | 477 | op12<0x1076; entry:hb19 evt 5 0x0 | yes |
| 0x102c | hb | 632 | op12<0x1062 |  |
| 0x102d | hb | 300 | op12<0x1071 |  |
| 0x102e | hb | 301 | op12<0x1072; entry:hb00 evt 2 0x0 |  |
| 0x102f | hb | 311 | op12<0x300a |  |
| 0x1030 | hb | - | entry:hb13 evt 3 0x0 |  |
| 0x1031 | hb | 264 | op12<0x105f | yes |
| 0x1032 | hb | 363 | op12<0x1060; entry:hb09 evt 2 0x0 |  |
| 0x1033 | hb | 364 | entry:hb13 evt 4 0x0 |  |
| 0x1034 | hb | 370 | op12<0x2403 |  |
| 0x1035 | hb | 365 | entry:hb13 evt 5 0x9 |  |
| 0x1036 | hb | 371 | entry:hb13 evt 6 0x0 | yes |
| 0x1037 | hb | - |  |  |
| 0x1038 | hb | 372 | entry:hb09 evt 3 0x0 |  |
| 0x1039 | hb | 378 | op12<0x2407 |  |
| 0x103a | hb | - |  |  |
| 0x103b | hb | 379 | op12<0x1061; entry:hb13 evt 8 0x0 |  |
| 0x103c | hb | 182 | entry:hb09 evt 51 0xf; entry:hb09 evt 51 0x7 | yes |
| 0x103d | hb | 187 | op12<0x105e; entry:hb08 evt 52 0x7 | yes |
| 0x103e | hb | - |  |  |
| 0x103f | hb | - |  |  |
| 0x1040 | hb | 466 | entry:hb04 evt 55 0x10 | yes |
| 0x1041 | hb | - |  |  |
| 0x1042 | hb | - |  |  |
| 0x1043 | hb | 373 | entry:hb09 evt 58 0xf; entry:hb09 evt 58 0x7 | yes |
| 0x1044 | hb | - |  |  |
| 0x1045 | hb | 409 | entry:hb05 evt 3 0xa |  |
| 0x1046 | hb | 447 | entry:hb19 evt 61 0x0 | yes |
| 0x1047 | hb | 467 | entry:hb16 btl 87 0x7; entry:hb16 evt 62 0x7 | yes |
| 0x1048 | hb | 468 | entry:hb16 btl 88 0x7; entry:hb16 evt 63 0x7 | yes |
| 0x1049 | hb | 469 | entry:hb16 btl 89 0x7; entry:hb16 evt 64 0x7 | yes |
| 0x104a | hb | 470 | entry:hb16 btl 90 0x1; entry:hb16 evt 65 0x1 |  |
| 0x104b | hb | 476 | entry:hb01 evt 1 0x0 | yes |
| 0x104c | hb | 633 | op12<0x1063; entry:hb10 evt 10 0x0 |  |
| 0x104d | hb | 611 | op12<0x4416 |  |
| 0x104e | hb | 616 | entry:hb13 evt 12 0x0 |  |
| 0x104f | hb | - |  |  |
| 0x1050 | hb | - |  |  |
| 0x1051 | hb | 621 | op12<0x441b |  |
| 0x1052 | hb | 622 | entry:hb05 evt 95 0x0 |  |
| 0x1053 | hb | 521 | op12<0x4423 | yes |
| 0x1054 | hb | 522 | entry:hb05 evt 96 0x0 | yes |
| 0x1055 | hb | 523 | entry:hb18 evt 10 0x0 | yes |
| 0x1056 | hb | 524 | entry:hb09 evt 12 0x0 | yes |
| 0x1057 | hb | - |  |  |
| 0x1058 | hb | - |  |  |
| 0x1059 | hb | - |  |  |
| 0x105a | hb | 475 | entry:hb17 evt 66 0x7 | yes |
| 0x105b | hb | 0 | op12<0x0800 |  |
| 0x105c | hb | 177 | op12<0x1000 | yes |
| 0x105d | hb | 178 | op12<0x1001 |  |
| 0x105e | hb | 187 | op12<0x103d | yes |
| 0x105f | hb | 264 | op12<0x1031; link 2 of [1:0x200b 1:0x140f 1:0x1822] | yes |
| 0x1060 | hb | 363 | op12<0x1032 |  |
| 0x1061 | hb | 379 | op12<0x103b |  |
| 0x1062 | hb | 632 | op12<0x102c; link 2 of [1:0x1826 1:0x2830] |  |
| 0x1063 | hb | 633 | op12<0x104c |  |
| 0x1064 | hb | 635 | entry:hb09 evt 10 0x0 |  |
| 0x1065 | hb | 636 | entry:hb09 evt 72 0xf; entry:hb09 evt 72 0x7 | yes |
| 0x1066 | hb | 637 | entry:hb13 evt 10 0x0 |  |
| 0x1067 | hb | - |  |  |
| 0x1068 | hb | 639 | entry:hb12 evt 10 0x0 |  |
| 0x1069 | hb | 640 | entry:hb09 evt 11 0x0 |  |
| 0x106a | hb | - |  |  |
| 0x106b | hb | 642 | entry:hb13 evt 11 0x0 |  |
| 0x106c | hb | 650 | entry:hb05 evt 12 0x0 |  |
| 0x106d | hb | 651 | entry:hb05 evt 13 0x0 |  |
| 0x106e | hb | 653 | entry:hb05 evt 71 0x0 |  |
| 0x106f | hb | 634 | entry:hb10 evt 11 0x9 |  |
| 0x1070 | hb | - | op12<0x1073; op12<0x300d |  |
| 0x1071 | hb | 300 | op12<0x102d; link 3 of [1:0x200b 1:0x140f 1:0x1822] |  |
| 0x1072 | hb | 301 | op12<0x102e |  |
| 0x1073 | hb | - | op12<0x1070 |  |
| 0x1074 | hb | 397 | op12<0x1009 |  |
| 0x1075 | hb | 398 | op12<0x100a |  |
| 0x1076 | hb | 477 | op12<0x102b |  |
| 0x1077 | hb | 525 | op12<0x108b |  |
| 0x1078 | hb | 185 | entry:hb01 evt 2 0x0 |  |
| 0x1079 | hb | 186 | entry:hb08 evt 3 0x0 |  |
| 0x107a | hb | 453 | entry:hb18 evt 73 0x7 | yes |
| 0x107b | hb | 493 | entry:hb06 evt 18 0x9 |  |
| 0x107c | hb | 590 | entry:hb01 evt 22 0x9 |  |
| 0x107d | hb | 591 | entry:hb01 evt 75 0x10 | yes |
| 0x107e | hb | 591 | op12<0x107d | yes |
| 0x107f | hb | 596 | entry:hb01 evt 20 0x9 |  |
| 0x1080 | hb | 592 | entry:hb10 evt 8 0x9 |  |
| 0x1081 | hb | 444 | entry:hb05 evt 17 0x0 | yes |
| 0x1082 | hb | 445 | entry:hb05 evt 18 0x0 | yes |
| 0x1083 | hb | 466 | op12<0x1040; load:bb15 btl 82 | yes |
| 0x1084 | hb | - | op12<0x242d |  |
| 0x1085 | hb | - |  |  |
| 0x1086 | hb | 449 | entry:hb20 evt 86 0x7 | yes |
| 0x1087 | hb | - | entry:hb10 evt 17 0x9 |  |
| 0x1088 | hb | 400 | entry:hb10 evt 18 0xa |  |
| 0x1089 | hb | - |  |  |
| 0x108a | hb | 619 | op12<0x4419; entry:hb06 evt 93 0x0 |  |
| 0x108b | hb | 525 | op12<0x1077; entry:hb06 evt 94 0x0 | yes |
| 0x108c | hb | 430 | op12<0x4436 | yes |
| 0x108d | hb | 434 | op7<0x108e; entry:hb05 evt 11 0x3c |  |
| 0x108e | hb | 436 | op7<0x108d; entry:hb05 evt 11 0x3d |  |
| 0x108f | hb | 623 | op12<0x441c |  |
| 0x1090 | hb | 627 | op12<0x441d |  |
| 0x1091 | hb | 515 | op12<0x4420 |  |
| 0x1092 | hb | 519 | op12<0x4421 |  |
| 0x1093 | hb | - |  |  |
| 0x1094 | hb | - |  |  |
| 0x1095 | hb | 638 | entry:hb05 evt 102 0x0 |  |
| 0x1096 | hb | 641 | entry:hb05 evt 103 0x0 |  |
| 0x1097 | hb | 432 | op12<0x440f |  |
| 0x1098 | hb | - | entry:hb01 evt 92 0x0 |  |
| 0x1099 | hb | 597 | entry:hb01 evt 19 0x1 |  |
| 0x109a | hb | 400 | op12<0x100c; op12<0x1088 |  |
| 0x109b | hb | - | entry:hb32 evt 115 0x10 |  |
| 0x109c | hb | 726 | entry:hb33 evt 142 0x10 | yes |
| 0x109d | hb | 360 | entry:hb33 evt 155 0x10; entry:hb33 evt 143 0x10 | yes |
| 0x109e | hb | - | entry:hb34 evt 151 0x10 |  |
| 0x109f | hb | 490 | entry:hb38 evt 145 0x10 | yes |
| 0x10a0 | hb | - |  |  |
| 0x10a1 | hb | - | link 2 of [1:0x4848 1:0x108b] |  |
| 0x10a2 | hb | - |  |  |
| 0x10a3 | hb | 494 | entry:hb21 evt 1 0x9 |  |
| 0x10a4 | hb | 495 | entry:hb21 evt 2 0x7; obj:F_HB070 0:14 |  |
| 0x10a5 | hb | 496 | entry:hb24 evt 1 0x7 | yes |
| 0x10a6 | hb | - |  |  |
| 0x10a7 | hb | 497 | entry:hb24 evt 2 0x7 | yes |
| 0x10a8 | hb | 799 | link 2 of [1:0x10a7 1:0x4842] |  |
| 0x10a9 | hb | 499 | entry:hb22 evt 1 0x7 | yes |
| 0x10aa | hb | - | entry:hb25 evt 1 0x7 |  |
| 0x10ab | hb | - | entry:hb25 evt 2 0x7 |  |
| 0x10ac | hb | - | entry:hb25 evt 3 0x7 |  |
| 0x10ad | hb | - |  |  |
| 0x10ae | hb | - |  |  |
| 0x10af | hb | - |  |  |
| 0x10b0 | hb | - | entry:hb32 evt 146 0x10 |  |
| 0x10b1 | hb | - | entry:hb33 evt 147 0x10 |  |
| 0x10b2 | hb | - | entry:hb34 evt 152 0x10 |  |
| 0x10b3 | hb | - |  |  |
| 0x10b4 | hb | - |  |  |
| 0x10b5 | hb | - | entry:hb04 evt 114 0x10 |  |
| 0x10b6 | hb | - |  |  |
| 0x10b7 | hb | - | entry:hb38 evt 150 0x10 |  |
| 0x10b8 | hb | - | entry:hb33 evt 148 0x10 |  |
| 0x10b9 | hb | - |  |  |
| 0x10ba | hb | - | entry:hb25 evt 4 0x1 |  |
| 0x10bb | hb | - | entry:hb26 evt 1 0xa1 |  |
| 0x10bc | hb | - | entry:hb26 evt 3 0x0 |  |
| 0x10bd | hb | - | entry:hb02 evt 3 0x7 |  |
| 0x10be | hb | - | entry:hb25 evt 2 0x1 |  |
| 0x10bf | hb | - | entry:hb25 evt 3 0x1 |  |
| 0x10c0 | hb | - | entry:hb24 evt 2 0x1 |  |
| 0x10c1 | hb | 498 | entry:hb24 evt 3 0x1 | yes |
| 0x10c2 | hb | - | link 13 of [1:0x1427 1:0x4851 1:0x484e 1:0x4850 1:0x4852 1:0x484f 1:0x10b5 1:0x10b8 1:0x10b1 1:0x10b7 1:0x10b0 1:0x10b2 1:0x8dc] |  |
| 0x10c3 | hb | - | obj:M_EX350_09 0:14 |  |
| 0x10c4 | hb | - | obj:M_EX350_13 0:14 |  |
| 0x1400 | bb | 187 | op12<0x103d; op12<0x140c | yes |
| 0x1401 | bb | 189 | op12<0x140d; entry:bb00 evt 1 0x0 |  |
| 0x1402 | bb | 190 | entry:bb01 evt 1 0x0 |  |
| 0x1403 | bb | - |  |  |
| 0x1404 | bb | - |  |  |
| 0x1405 | bb | 213 | entry:bb05 evt 78 0x10 | yes |
| 0x1406 | bb | 214 | entry:bb05 evt 79 0x10 | yes |
| 0x1407 | bb | 192 | entry:bb00 evt 2 0x0 |  |
| 0x1408 | bb | 199 | entry:bb11 evt 1 0x0 |  |
| 0x1409 | bb | 194 | entry:bb02 evt 2 0x0 |  |
| 0x140a | bb | - | entry:bb15 evt 82 0x10 |  |
| 0x140b | bb | 0 | op12<0x0800 |  |
| 0x140c | bb | 187 | op12<0x1400 | yes |
| 0x140d | bb | 189 | op12<0x1401 |  |
| 0x140e | bb | 207 | entry:bb03 evt 1 0x0 |  |
| 0x140f | bb | 215 | op12<0x1415 |  |
| 0x1410 | bb | 477 | op12<0x1418; link 1 of [1:0x1076] |  |
| 0x1411 | bb | 479 | op12<0x1419 |  |
| 0x1412 | bb | - | op12<0x1428 |  |
| 0x1413 | bb | - |  |  |
| 0x1414 | bb | - |  |  |
| 0x1415 | bb | 215 | op12<0x140f; entry:bb14 evt 1 0x0 |  |
| 0x1416 | bb | - |  |  |
| 0x1417 | bb | - |  |  |
| 0x1418 | bb | 477 | op12<0x102b; op12<0x1410 |  |
| 0x1419 | bb | 479 | op12<0x1411; entry:bb02 evt 10 0x0 | yes |
| 0x141a | bb | - |  |  |
| 0x141b | bb | - |  |  |
| 0x141c | bb | 481 | entry:bb00 evt 11 0x9 |  |
| 0x141d | bb | 482 | entry:bb04 evt 10 0x0 | yes |
| 0x141e | bb | - |  |  |
| 0x141f | bb | 484 | entry:bb03 evt 10 0x0 | yes |
| 0x1420 | bb | - |  |  |
| 0x1421 | bb | 486 | entry:bb09 evt 22 0x1 |  |
| 0x1422 | bb | - | entry:bb00 evt 12 0x0 |  |
| 0x1423 | bb | - |  |  |
| 0x1424 | bb | 490 | op12<0x109f | yes |
| 0x1425 | bb | - | entry:bb06 evt 10 0x0 |  |
| 0x1426 | bb | - | entry:bb13 evt 10 0x0 |  |
| 0x1427 | bb | - | entry:bb15 evt 97 0x10 |  |
| 0x1428 | bb | - | op12<0x1412; entry:bb06 evt 11 0x0 |  |
| 0x1429 | bb | 191 | entry:bb01 evt 68 0xf |  |
| 0x142a | bb | 200 | entry:bb11 evt 72 0x10 | yes |
| 0x142b | bb | 208 | entry:bb03 evt 69 0x10 | yes |
| 0x142c | bb | - |  |  |
| 0x142d | bb | - | obj:M_EX350_03 0:14 |  |
| 0x142e | bb | - |  |  |
| 0x142f | bb | - |  |  |
| 0x1430 | bb | - |  |  |
| 0x1431 | bb | - |  |  |
| 0x1432 | bb | 195 | entry:bb08 evt 2 0x0 |  |
| 0x1433 | bb | 196 | entry:bb08 evt 3 0x9 |  |
| 0x1434 | bb | 197 | entry:bb08 evt 95 0x7 | yes |
| 0x1435 | bb | - |  |  |
| 0x1436 | bb | 201 | entry:bb10 evt 1 0x0 |  |
| 0x1437 | bb | 202 | entry:bb11 evt 2 0x9 |  |
| 0x1438 | bb | 204 | entry:bb12 evt 1 0x0 |  |
| 0x1439 | bb | 205 | entry:bb12 evt 2 0x7 | yes |
| 0x143a | bb | - |  |  |
| 0x143b | bb | 209 | entry:bb02 evt 1 0x9 |  |
| 0x143c | bb | 210 | entry:bb00 evt 3 0x0 |  |
| 0x143d | bb | 212 | entry:bb04 evt 1 0x0 |  |
| 0x143e | bb | - |  |  |
| 0x143f | bb | - |  |  |
| 0x1440 | bb | - |  |  |
| 0x1441 | bb | - |  |  |
| 0x1442 | bb | - |  |  |
| 0x1443 | bb | 480 | entry:bb00 evt 10 0x0 | yes |
| 0x1444 | bb | - |  |  |
| 0x1445 | bb | - |  |  |
| 0x1446 | bb | - |  |  |
| 0x1447 | bb | 485 | entry:bb09 evt 10 0x0 |  |
| 0x1448 | bb | 487 | entry:bb03 evt 11 0x9 |  |
| 0x1449 | bb | - |  |  |
| 0x144a | bb | - | entry:bb02 evt 11 0x9 |  |
| 0x144b | bb | - |  |  |
| 0x144c | bb | - |  |  |
| 0x144d | bb | - |  |  |
| 0x144e | bb | 203 | entry:bb11 evt 3 0x1 |  |
| 0x144f | bb | 483 | entry:bb04 evt 74 0x7 | yes |
| 0x1450 | bb | - | entry:bb00 evt 75 0x7 |  |
| 0x1451 | bb | - |  |  |
| 0x1452 | bb | 198 | entry:bb08 evt 5 0x1 |  |
| 0x1453 | bb | 206 | entry:bb12 evt 3 0x1 |  |
| 0x1454 | bb | 211 | entry:bb00 evt 4 0x1 |  |
| 0x1455 | bb | - | entry:bb00 evt 13 0x1 |  |
| 0x1800 | he | 215 | op12<0x181f |  |
| 0x1801 | he | 216 | op12<0x1820; entry:he00 evt 1 0x0 |  |
| 0x1802 | he | - |  |  |
| 0x1803 | he | - |  |  |
| 0x1804 | he | 219 | entry:he15 evt 1 0x0 |  |
| 0x1805 | he | - |  |  |
| 0x1806 | he | 222 | entry:he06 evt 65 0x0 | yes |
| 0x1807 | he | 477 | exe:0x102b rule (FUN_14039afc0) |  |
| 0x1808 | he | - |  |  |
| 0x1809 | he | - |  |  |
| 0x180a | he | - |  |  |
| 0x180b | he | - |  |  |
| 0x180c | he | - |  |  |
| 0x180d | he | - |  |  |
| 0x180e | he | 230 | entry:he06 evt 66 0x0 |  |
| 0x180f | he | 231 | entry:he07 evt 1 0x0 |  |
| 0x1810 | he | - |  |  |
| 0x1811 | he | 233 | entry:he04 evt 1 0x0 |  |
| 0x1812 | he | - |  |  |
| 0x1813 | he | 236 | entry:he06 evt 67 0x0 |  |
| 0x1814 | he | 237 | entry:he04 evt 2 0x0 |  |
| 0x1815 | he | - |  |  |
| 0x1816 | he | 239 | entry:he01 evt 2 0x9 |  |
| 0x1817 | he | 243 | op7<0x1819; entry:he00 evt 140 0x7 | yes |
| 0x1818 | he | 241 | entry:he00 evt 2 0x0 |  |
| 0x1819 | he | - | op7<0x1817; entry:he00 evt 140 0xf |  |
| 0x181a | he | 248 | op7<0x181b; entry:he00 evt 141 0x7 | yes |
| 0x181b | he | - | op7<0x181a; entry:he00 evt 141 0xf |  |
| 0x181c | he | 252 | entry:he00 evt 68 0x0 |  |
| 0x181d | he | 0 | op12<0x0800 |  |
| 0x181e | he | 254 | entry:he17 evt 1 0x9 |  |
| 0x181f | he | 215 | op12<0x1800; link 1 of [1:0x200b 1:0x140f] |  |
| 0x1820 | he | 216 | op12<0x1801 |  |
| 0x1821 | he | 257 | entry:he08 evt 1 0x0 |  |
| 0x1822 | he | 264 | op12<0x182f | yes |
| 0x1823 | he | 477 | op12<0x1807; op12<0x1809; link 2 of [1:0x200f 1:0x1412] |  |
| 0x1824 | he | 260 | entry:he08 evt 2 0x0 |  |
| 0x1825 | he | 526 | op12<0x1866; op12<0x1867 |  |
| 0x1826 | he | 545 | op12<0x1877 |  |
| 0x1827 | he | 263 | entry:he02 evt 1 0x0 |  |
| 0x1828 | he | - |  |  |
| 0x1829 | he | 314 | link 1 of [2:0x7] |  |
| 0x182a | he | - |  |  |
| 0x182b | he | - |  |  |
| 0x182c | he | - |  |  |
| 0x182d | he | - |  |  |
| 0x182e | he | - |  |  |
| 0x182f | he | 264 | op12<0x1822; entry:he18 evt 171 0x10 | yes |
| 0x1830 | he | - |  |  |
| 0x1831 | he | 529 | entry:he03 evt 15 0x9 |  |
| 0x1832 | he | - |  |  |
| 0x1833 | he | 217 | entry:he03 evt 197 0x0 |  |
| 0x1834 | he | 234 | entry:he03 evt 198 0x0 |  |
| 0x1835 | he | 544 | entry:he03 evt 199 0x0 |  |
| 0x1836 | he | 215 | op12<0x1800; load:he06 btl 112 |  |
| 0x1837 | he | 225 | op12<0x1849; load:he05 btl 111; load:he07 btl 114 |  |
| 0x1838 | he | 535 | entry:he13 evt 71 0x0 |  |
| 0x1839 | he | 536 | entry:he06 evt 10 0x0 |  |
| 0x183a | he | 234 | op12<0x1834; load:he00 btl 140; load:he00 btl 141; load:he08 btl 115; load:he08 btl 116; load:he17 btl 123; load:he18 btl 171 |  |
| 0x183b | he | 539 | entry:he13 evt 10 0x0 |  |
| 0x183c | he | 264 | op12<0x182f | yes |
| 0x183d | he | 541 | entry:he13 evt 11 0x0 |  |
| 0x183e | he | - | entry:he09 evt 189 0x7 |  |
| 0x183f | he | - |  |  |
| 0x1840 | he | - | entry:he09 evt 190 0x7 |  |
| 0x1841 | he | - | entry:he09 evt 191 0x7 |  |
| 0x1842 | he | - |  |  |
| 0x1843 | he | 218 | entry:he03 evt 2 0x9 |  |
| 0x1844 | he | - | entry:he09 evt 192 0x7 |  |
| 0x1845 | he | 220 | entry:he10 evt 1 0x0 |  |
| 0x1846 | he | 223 | entry:he05 evt 1 0x0 |  |
| 0x1847 | he | - | entry:he09 evt 193 0x7 |  |
| 0x1848 | he | 224 | entry:he06 evt 2 0x0 |  |
| 0x1849 | he | 225 | entry:he06 evt 112 0xf |  |
| 0x184a | he | 226 | entry:he05 evt 3 0x0 |  |
| 0x184b | he | 227 | entry:he05 evt 111 0x1 |  |
| 0x184c | he | 228 | entry:he10 evt 3 0x0 |  |
| 0x184d | he | - | entry:he09 evt 194 0x7 |  |
| 0x184e | he | 232 | entry:he07 evt 114 0x10 | yes |
| 0x184f | he | - | entry:he09 evt 195 0x7 |  |
| 0x1850 | he | - |  |  |
| 0x1851 | he | - | entry:he09 evt 196 0x7 |  |
| 0x1852 | he | 238 | entry:he01 evt 1 0x0 |  |
| 0x1853 | he | 540 | entry:he19 evt 201 0xf |  |
| 0x1854 | he | 240 | entry:he04 evt 3 0x0 |  |
| 0x1855 | he | 542 | entry:he19 evt 202 0x10 | yes |
| 0x1856 | he | - |  |  |
| 0x1857 | he | 249 | entry:he00 evt 4 0x9 |  |
| 0x1858 | he | 250 | entry:he03 evt 5 0x0 |  |
| 0x1859 | he | 253 | entry:he11 evt 1 0x1 |  |
| 0x185a | he | - |  |  |
| 0x185b | he | 255 | entry:he17 evt 123 0x7 | yes |
| 0x185c | he | 256 | entry:he12 evt 1 0x9 |  |
| 0x185d | he | - |  |  |
| 0x185e | he | 258 | entry:he08 evt 115 0xf |  |
| 0x185f | he | 259 | entry:he12 evt 2 0x0 |  |
| 0x1860 | he | - |  |  |
| 0x1861 | he | 261 | entry:he08 evt 116 0x10 | yes |
| 0x1862 | he | 262 | entry:he03 evt 7 0x0 |  |
| 0x1863 | he | - |  |  |
| 0x1864 | he | - |  |  |
| 0x1865 | he | - | entry:he03 evt 10 0x0 |  |
| 0x1866 | he | 526 | entry:he03 evt 11 0x0 |  |
| 0x1867 | he | - | entry:he03 evt 12 0x0 |  |
| 0x1868 | he | - |  |  |
| 0x1869 | he | - |  |  |
| 0x186a | he | - |  |  |
| 0x186b | he | - |  |  |
| 0x186c | he | - |  |  |
| 0x186d | he | 531 | entry:he03 evt 17 0x0 |  |
| 0x186e | he | 532 | entry:he07 evt 10 0x0 |  |
| 0x186f | he | 533 | entry:he03 evt 18 0x9 |  |
| 0x1870 | he | - |  |  |
| 0x1871 | he | - |  |  |
| 0x1872 | he | - | link 1 of [1:0x1844] |  |
| 0x1873 | he | - | op7<0x1874; entry:he04 evt 19 0x21; entry:he04 evt 20 0x21 |  |
| 0x1874 | he | - | op7<0x1873; entry:he04 evt 20 0x0 |  |
| 0x1875 | he | - | op12<0x109e |  |
| 0x1876 | he | - | obj:M_EX350_06 0:14; obj:M_EX350_06_SU 0:14 |  |
| 0x1877 | he | 545 | op12<0x1826; entry:he14 evt 10 0x0 |  |
| 0x1878 | he | 528 | entry:he09 evt 124 0x7 | yes |
| 0x1879 | he | 530 | entry:he09 evt 125 0x7 | yes |
| 0x187a | he | 537 | entry:he06 evt 126 0x7 | yes |
| 0x187b | he | - |  |  |
| 0x187c | he | - |  |  |
| 0x187d | he | 527 | entry:he03 evt 13 0x9 |  |
| 0x187e | he | - | entry:he09 evt 124 0x8 |  |
| 0x187f | he | - | entry:he09 evt 125 0x8 |  |
| 0x1c00 | al | 654 | op12<0x1c1a; op12<0x401e |  |
| 0x1c01 | al | - | entry:al14 evt 11 0x26; entry:al14 evt 11 0x9 |  |
| 0x1c02 | al | 656 | entry:al00 evt 57 0xf |  |
| 0x1c03 | al | - | entry:al14 evt 12 0x0 |  |
| 0x1c04 | al | - | entry:al14 evt 86 0x7 |  |
| 0x1c05 | al | - | entry:al14 evt 13 0xf |  |
| 0x1c06 | al | 660 | entry:al00 evt 3 0x0 |  |
| 0x1c07 | al | - | entry:al14 evt 14 0x0 |  |
| 0x1c08 | al | - |  |  |
| 0x1c09 | al | 663 | entry:al07 evt 1 0x0 |  |
| 0x1c0a | al | - | entry:al14 evt 15 0x9 |  |
| 0x1c0b | al | - | entry:al14 evt 16 0x0 |  |
| 0x1c0c | al | 675 | entry:al10 evt 1 0x0 |  |
| 0x1c0d | al | - | entry:al14 evt 87 0x7 |  |
| 0x1c0e | al | - |  |  |
| 0x1c0f | al | - |  |  |
| 0x1c10 | al | - |  |  |
| 0x1c11 | al | - |  |  |
| 0x1c12 | al | 680 | entry:al03 evt 59 0x10 | yes |
| 0x1c13 | al | 681 | entry:al04 evt 1 0x0 |  |
| 0x1c14 | al | 682 | op12<0x1c1c; entry:al03 evt 3 0x0 |  |
| 0x1c15 | al | - | op12<0x1c1d |  |
| 0x1c16 | al | - | op12<0x1c1e; entry:al04 evt 10 0x0 |  |
| 0x1c17 | al | - |  |  |
| 0x1c18 | al | - |  |  |
| 0x1c19 | al | 0 | op12<0x0800 |  |
| 0x1c1a | al | 654 | op12<0x1c00 |  |
| 0x1c1b | al | 655 | op12<0x1c23 |  |
| 0x1c1c | al | 682 | op12<0x1c14 |  |
| 0x1c1d | al | - | op12<0x1c15; link 2 of [1:0x4050 1:0x1c1c] |  |
| 0x1c1e | al | - | op12<0x1c16 |  |
| 0x1c1f | al | - | entry:al03 evt 10 0x0 |  |
| 0x1c20 | al | - | op12<0x1c3c |  |
| 0x1c21 | al | - | entry:al14 evt 61 0x7 |  |
| 0x1c22 | al | 676 | entry:al10 evt 58 0x7 | yes |
| 0x1c23 | al | 655 | op12<0x1c1b; entry:al00 evt 1 0x0 |  |
| 0x1c24 | al | 657 | entry:al02 evt 1 0x0 |  |
| 0x1c25 | al | 658 | entry:al03 evt 1 0x0 |  |
| 0x1c26 | al | 659 | entry:al00 evt 2 0x0 |  |
| 0x1c27 | al | 661 | entry:al02 evt 2 0x0 |  |
| 0x1c28 | al | 662 | entry:al00 evt 4 0x0 |  |
| 0x1c29 | al | 664 | entry:al07 evt 2 0x1 |  |
| 0x1c2a | al | - |  |  |
| 0x1c2b | al | 665 | entry:al09 evt 1 0x9 |  |
| 0x1c2c | al | 666 | entry:al09 evt 2 0x7 | yes |
| 0x1c2d | al | 669 | entry:al13 evt 79 0x7 | yes |
| 0x1c2e | al | 670 | entry:al13 evt 2 0xc |  |
| 0x1c2f | al | 677 | entry:al02 evt 3 0x0 |  |
| 0x1c30 | al | 678 | entry:al00 evt 5 0x0 |  |
| 0x1c31 | al | 679 | entry:al03 evt 2 0x0 |  |
| 0x1c32 | al | - | entry:al15 evt 10 0x0 |  |
| 0x1c33 | al | - | entry:al06 evt 10 0x0 |  |
| 0x1c34 | al | - | entry:al14 evt 10 0x0 |  |
| 0x1c35 | al | - |  |  |
| 0x1c36 | al | - | entry:al11 evt 10 0x9 |  |
| 0x1c37 | al | - |  |  |
| 0x1c38 | al | - | entry:al06 evt 11 0x0 |  |
| 0x1c39 | al | - | entry:al00 evt 22 0x9 |  |
| 0x1c3a | al | - | entry:al05 evt 10 0x0 |  |
| 0x1c3b | al | - | entry:al05 evt 62 0x10 |  |
| 0x1c3c | al | - | op12<0x1c20; entry:al00 evt 10 0x0 |  |
| 0x1c3d | al | - |  |  |
| 0x1c3e | al | - |  |  |
| 0x1c3f | al | - |  |  |
| 0x1c40 | al | - |  |  |
| 0x1c41 | al | - |  |  |
| 0x1c42 | al | - |  |  |
| 0x1c43 | al | - |  |  |
| 0x1c44 | al | - |  |  |
| 0x1c45 | al | - |  |  |
| 0x1c46 | al | - |  |  |
| 0x1c47 | al | 667 | entry:al09 evt 3 0x0 | yes |
| 0x1c48 | al | - |  |  |
| 0x1c49 | al | - |  |  |
| 0x1c4a | al | - | entry:al14 evt 17 0x7; entry:al14 evt 17 0x7; entry:al14 evt 17 0x7; entry:al14 evt 18 0x7; entry:al14 evt 18 0x7; entry:al14 evt 18 0x7 |  |
| 0x1c4b | al | - | entry:al14 evt 102 0x7; entry:al14 evt 101 0x7; entry:al14 evt 100 0x7 |  |
| 0x1c4c | al | - |  |  |
| 0x1c4d | al | - |  |  |
| 0x1c4e | al | - | entry:al00 evt 21 0x1 |  |
| 0x1c4f | al | - | entry:al14 evt 17 0x1 |  |
| 0x1c50 | al | - | op12<0x109b |  |
| 0x1c51 | al | - | obj:M_EX350_05 0:14 |  |
| 0x2000 | mu | 187 | op12<0x103d; op12<0x200a | yes |
| 0x2001 | mu | 266 | entry:mu00 evt 2 0x0 |  |
| 0x2002 | mu | 293 | entry:mu02 evt 3 0x0 |  |
| 0x2003 | mu | 294 | entry:mu02 evt 4 0x1 |  |
| 0x2004 | mu | - |  |  |
| 0x2005 | mu | - |  |  |
| 0x2006 | mu | - |  |  |
| 0x2007 | mu | - |  |  |
| 0x2008 | mu | 0 | op12<0x0800 |  |
| 0x2009 | mu | 265 | op12<0x2024 |  |
| 0x200a | mu | 187 | op12<0x2000 | yes |
| 0x200b | mu | 300 | op12<0x2012 |  |
| 0x200c | mu | 546 | op12<0x2040 |  |
| 0x200d | mu | 477 | op12<0x2013; link 1 of [1:0x1076] |  |
| 0x200e | mu | 291 | entry:mu06 evt 1 0x0 |  |
| 0x200f | mu | 564 | op12<0x2023 |  |
| 0x2010 | mu | 296 | entry:mu08 evt 74 0x7 | yes |
| 0x2011 | mu | - |  |  |
| 0x2012 | mu | 300 | op12<0x200b; entry:mu09 evt 105 0x0 | yes |
| 0x2013 | mu | 477 | op12<0x102b; op12<0x200d |  |
| 0x2014 | mu | - |  |  |
| 0x2015 | mu | 547 | entry:mu06 evt 10 0x0 | yes |
| 0x2016 | mu | - |  |  |
| 0x2017 | mu | 550 | entry:mu07 evt 76 0xf |  |
| 0x2018 | mu | 288 | op12<0x203b; load:mu07 btl 76; load:mu07 btl 106; load:mu08 btl 81; load:mu08 btl 79; load:mu08 btl 74; load:mu09 btl 75; load:mu10 btl 78 | yes |
| 0x2019 | mu | 552 | entry:mu11 evt 64 0x0 |  |
| 0x201a | mu | - |  |  |
| 0x201b | mu | 555 | entry:mu08 evt 81 0x7 | yes |
| 0x201c | mu | - |  |  |
| 0x201d | mu | - |  |  |
| 0x201e | mu | 559 | entry:mu10 evt 78 0x7 | yes |
| 0x201f | mu | - |  |  |
| 0x2020 | mu | 561 | entry:mu10 evt 13 0x1; entry:mu10 evt 14 0x0 |  |
| 0x2021 | mu | 271 | entry:mu01 evt 7 0x0 | yes |
| 0x2022 | mu | 563 | entry:mu08 evt 79 0x10 | yes |
| 0x2023 | mu | 564 | op12<0x200f; entry:mu11 evt 11 0x0 | yes |
| 0x2024 | mu | 265 | op12<0x2009; entry:mu00 evt 1 0x0 |  |
| 0x2025 | mu | 267 | entry:mu01 evt 1 0x9 |  |
| 0x2026 | mu | 268 | entry:mu01 evt 68 0x7 | yes |
| 0x2027 | mu | - |  |  |
| 0x2028 | mu | - |  |  |
| 0x2029 | mu | - |  |  |
| 0x202a | mu | - |  |  |
| 0x202b | mu | - |  |  |
| 0x202c | mu | 270 | entry:mu02 evt 69 0x7 | yes |
| 0x202d | mu | - |  |  |
| 0x202e | mu | - |  |  |
| 0x202f | mu | - |  |  |
| 0x2030 | mu | 279 | entry:mu01 evt 70 0x7 | yes |
| 0x2031 | mu | 275 | entry:mu01 evt 10 0x0 | yes |
| 0x2032 | mu | 279 | link 3 of [1:0x202c 1:0x204e 1:0x2030] | yes |
| 0x2033 | mu | 280 | entry:mu01 evt 12 0x0 |  |
| 0x2034 | mu | 281 | entry:mu03 evt 1 0x0 |  |
| 0x2035 | mu | 282 | entry:mu03 evt 71 0x1 |  |
| 0x2036 | mu | 283 | entry:mu04 evt 1 0x0 |  |
| 0x2037 | mu | 284 | entry:mu05 evt 1 0x9 |  |
| 0x2038 | mu | 285 | entry:mu05 evt 72 0x7 | yes |
| 0x2039 | mu | 286 | entry:mu12 evt 1 0x0 |  |
| 0x203a | mu | 287 | entry:mu07 evt 1 0x0 |  |
| 0x203b | mu | 288 | entry:mu07 evt 73 0x7 | yes |
| 0x203c | mu | 292 | entry:mu06 evt 2 0x1 |  |
| 0x203d | mu | 295 | entry:mu08 evt 1 0x0 |  |
| 0x203e | mu | 297 | entry:mu08 evt 2 0x1 |  |
| 0x203f | mu | 298 | entry:mu09 evt 1 0x9 |  |
| 0x2040 | mu | 546 | op12<0x200c; entry:mu12 evt 10 0x0 | yes |
| 0x2041 | mu | 549 | entry:mu07 evt 10 0x0 | yes |
| 0x2042 | mu | 551 | entry:mu06 evt 12 0x0 | yes |
| 0x2043 | mu | 553 | entry:mu08 evt 10 0x9 |  |
| 0x2044 | mu | 554 | entry:mu08 evt 11 0x0 | yes |
| 0x2045 | mu | 556 | entry:mu09 evt 10 0x9 |  |
| 0x2046 | mu | 557 | entry:mu10 evt 10 0x0 | yes |
| 0x2047 | mu | 558 | entry:mu10 evt 11 0x9 |  |
| 0x2048 | mu | - |  |  |
| 0x2049 | mu | 560 | entry:mu11 evt 10 0x0 | yes |
| 0x204a | mu | 562 | entry:mu08 evt 13 0x0 | yes |
| 0x204b | mu | - |  |  |
| 0x204c | mu | - |  |  |
| 0x204d | mu | - |  |  |
| 0x204e | mu | 274 | entry:mu02 evt 80 0x7 | yes |
| 0x204f | mu | - |  |  |
| 0x2050 | mu | - |  |  |
| 0x2051 | mu | - |  |  |
| 0x2052 | mu | - | entry:mu01 evt 14 0x0 |  |
| 0x2053 | mu | - |  |  |
| 0x2054 | mu | - |  |  |
| 0x2055 | mu | 548 | entry:mu06 evt 11 0x1 |  |
| 0x2056 | mu | - |  |  |
| 0x2057 | mu | 290 | entry:mu07 evt 2 0x4c |  |
| 0x2058 | mu | - | obj:M_EX350_04 0:14 |  |
| 0x2400 | po | 365 | op12<0x1035; op12<0x2439 |  |
| 0x2401 | po | 366 | op12<0x243a; entry:po00 evt 1 0x0 | yes |
| 0x2402 | po | 369 | entry:po02 evt 1 0x0 | yes |
| 0x2403 | po | 370 | entry:po02 evt 2 0x9 |  |
| 0x2404 | po | 373 | op12<0x1043 | yes |
| 0x2405 | po | 374 | entry:po00 evt 2 0x0 |  |
| 0x2406 | po | 377 | entry:po02 evt 3 0x0 |  |
| 0x2407 | po | 378 | op12<0x243b; entry:po02 evt 4 0x9 |  |
| 0x2408 | po | 380 | op12<0x243d; exe:torn page (FUN_14039aa80) |  |
| 0x2409 | po | 381 | op12<0x243c; entry:po00 evt 3 0x0 |  |
| 0x240a | po | 384 | entry:po04 evt 1 0x0 |  |
| 0x240b | po | 385 | entry:po04 evt 2 0x9 |  |
| 0x240c | po | - |  |  |
| 0x240d | po | - |  |  |
| 0x240e | po | 386 | entry:po06 evt 55 0x7 | yes |
| 0x240f | po | 387 | entry:po04 evt 4 0x0 | yes |
| 0x2410 | po | 503 | op12<0x2440; exe:torn page (FUN_14039aa80) |  |
| 0x2411 | po | 504 | op12<0x243f; entry:po00 evt 5 0x0 |  |
| 0x2412 | po | 599 | entry:po03 evt 1 0x0 |  |
| 0x2413 | po | 600 | entry:po03 evt 2 0x9 |  |
| 0x2414 | po | - |  |  |
| 0x2415 | po | - |  |  |
| 0x2416 | po | 601 | entry:po07 evt 57 0x7 | yes |
| 0x2417 | po | 602 | entry:po03 evt 4 0x0 | yes |
| 0x2418 | po | 647 | op12<0x2443; exe:torn page (FUN_14039aa80) |  |
| 0x2419 | po | 648 | op12<0x2442; entry:po00 evt 7 0x0 |  |
| 0x241a | po | 730 | entry:po05 evt 1 0x0 |  |
| 0x241b | po | 731 | entry:po05 evt 2 0x9 |  |
| 0x241c | po | - |  |  |
| 0x241d | po | - |  |  |
| 0x241e | po | 732 | entry:po08 evt 59 0x7 | yes |
| 0x241f | po | 733 | entry:po05 evt 4 0x0 | yes |
| 0x2420 | po | - | op12<0x2445; exe:torn page (FUN_14039aa80) |  |
| 0x2421 | po | - | op12<0x2444; entry:po00 evt 9 0x0 |  |
| 0x2422 | po | - | entry:po09 evt 1 0x0 |  |
| 0x2423 | po | - |  |  |
| 0x2424 | po | - |  |  |
| 0x2425 | po | - | entry:po09 evt 61 0x7 |  |
| 0x2426 | po | - | entry:po09 evt 3 0x0 |  |
| 0x2427 | po | - | op12<0x2448; exe:torn page (FUN_14039aa80) |  |
| 0x2428 | po | - | op12<0x2447; entry:po00 evt 11 0x0 |  |
| 0x2429 | po | - | entry:po01 evt 1 0x0 |  |
| 0x242a | po | - |  |  |
| 0x242b | po | - |  |  |
| 0x242c | po | - | entry:po01 evt 52 0x7 |  |
| 0x242d | po | - | op12<0x2449; entry:po01 evt 3 0x0 |  |
| 0x242e | po | - |  |  |
| 0x242f | po | - |  |  |
| 0x2430 | po | - |  |  |
| 0x2431 | po | - |  |  |
| 0x2432 | po | - |  |  |
| 0x2433 | po | - |  |  |
| 0x2434 | po | 388 | op12<0x243e; entry:po00 evt 4 0x0 |  |
| 0x2435 | po | 603 | op12<0x244a; entry:po00 evt 6 0x0 |  |
| 0x2436 | po | 735 | op12<0x2441; entry:po00 evt 8 0x0 |  |
| 0x2437 | po | - | op12<0x2446; entry:po00 evt 10 0x0 |  |
| 0x2438 | po | 0 | op12<0x0800 |  |
| 0x2439 | po | 365 | op12<0x2400 |  |
| 0x243a | po | 366 | op12<0x2401 |  |
| 0x243b | po | 378 | op12<0x2407 |  |
| 0x243c | po | 381 | op12<0x2409 |  |
| 0x243d | po | 380 | op12<0x2408 |  |
| 0x243e | po | 388 | op12<0x2434 |  |
| 0x243f | po | 504 | op12<0x2411 |  |
| 0x2440 | po | 503 | op12<0x2410 |  |
| 0x2441 | po | 735 | op12<0x2436 |  |
| 0x2442 | po | 648 | op12<0x2419 |  |
| 0x2443 | po | 647 | op12<0x2418 |  |
| 0x2444 | po | - | op12<0x2421 |  |
| 0x2445 | po | - | op12<0x2420 |  |
| 0x2446 | po | - | op12<0x2437 |  |
| 0x2447 | po | - | op12<0x2428 |  |
| 0x2448 | po | - | op12<0x2427 |  |
| 0x2449 | po | - | op12<0x242d |  |
| 0x244a | po | 603 | op12<0x2435 |  |
| 0x244b | po | - |  |  |
| 0x244c | po | - |  |  |
| 0x244d | po | - |  |  |
| 0x244e | po | - |  |  |
| 0x244f | po | - |  |  |
| 0x2450 | po | - | entry:po09 evt 61 0x8d; entry:po09 evt 61 0x8 |  |
| 0x2451 | po | - | entry:po09 evt 2 0x9 |  |
| 0x2452 | po | - | op7<0x2453; entry:po09 evt 12 0x9; entry:po09 evt 13 0x9; entry:po09 evt 14 0x9 |  |
| 0x2453 | po | - | op7<0x2452; entry:po09 evt 72 0x8d |  |
| 0x2800 | lk | 682 | op12<0x1c14; op12<0x282b; op12<0x381a |  |
| 0x2801 | lk | 687 | op12<0x282c; entry:lk16 evt 1 0x0 |  |
| 0x2802 | lk | 688 | entry:lk11 evt 1 0x0 |  |
| 0x2803 | lk | 689 | entry:lk06 evt 1 0x0 |  |
| 0x2804 | lk | 690 | entry:lk05 evt 1 0x0 |  |
| 0x2805 | lk | 691 | entry:lk05 evt 56 0x7 | yes |
| 0x2806 | lk | 692 | entry:lk00 evt 1 0x0 |  |
| 0x2807 | lk | 693 | entry:lk00 evt 2 0x9 |  |
| 0x2808 | lk | 694 | entry:lk04 evt 1 0x0 |  |
| 0x2809 | lk | 696 | entry:lk09 evt 1 0x0 |  |
| 0x280a | lk | 697 | entry:lk03 evt 2 0x0; entry:lk03 evt 62 0x0 |  |
| 0x280b | lk | 698 | entry:lk00 evt 3 0x0 |  |
| 0x280c | lk | 699 | entry:lk03 evt 4 0x0 |  |
| 0x280d | lk | 700 | entry:lk09 evt 2 0x0 |  |
| 0x280e | lk | 701 | entry:lk08 evt 1 0x0 |  |
| 0x280f | lk | 702 | entry:lk09 evt 3 0x0 |  |
| 0x2810 | lk | 703 | entry:lk09 evt 4 0x9 |  |
| 0x2811 | lk | 704 | entry:lk12 evt 1 0x0 |  |
| 0x2812 | lk | 705 | entry:lk04 evt 3 0x0 |  |
| 0x2813 | lk | 706 | entry:lk00 evt 4 0x0 |  |
| 0x2814 | lk | 708 | entry:lk02 evt 51 0x7 | yes |
| 0x2815 | lk | 709 | entry:lk13 evt 1 0x0 |  |
| 0x2816 | lk | 710 | entry:lk14 evt 55 0x10 | yes |
| 0x2817 | lk | - |  |  |
| 0x2818 | lk | - | op12<0x282e |  |
| 0x2819 | lk | - | op12<0x282f; entry:lk04 evt 10 0x0 |  |
| 0x281a | lk | - | entry:lk00 evt 10 0x0 |  |
| 0x281b | lk | - | entry:lk00 evt 11 0x9 |  |
| 0x281c | lk | - | entry:lk02 evt 10 0x4c; entry:lk02 evt 10 0x0 |  |
| 0x281d | lk | - | entry:lk01 evt 10 0x9 |  |
| 0x281e | lk | - | entry:lk05 evt 10 0x0 |  |
| 0x281f | lk | - |  |  |
| 0x2820 | lk | - | entry:lk00 evt 12 0x0 |  |
| 0x2821 | lk | - | entry:lk09 evt 10 0x0 |  |
| 0x2822 | lk | - | entry:lk09 evt 11 0x0 |  |
| 0x2823 | lk | - | entry:lk00 evt 13 0x0 |  |
| 0x2824 | lk | - |  |  |
| 0x2825 | lk | - | entry:lk15 evt 10 0x0 |  |
| 0x2826 | lk | - |  |  |
| 0x2827 | lk | 711 | op12<0x282d; entry:lk00 evt 5 0x0 |  |
| 0x2828 | lk | - | entry:lk05 evt 57 0x7 |  |
| 0x2829 | lk | - |  |  |
| 0x282a | lk | 0 | op12<0x0800 |  |
| 0x282b | lk | 682 | op12<0x2800; link 1 of [1:0x3834 1:0x1c1c] |  |
| 0x282c | lk | 687 | op12<0x2801 |  |
| 0x282d | lk | 711 | op12<0x2827 |  |
| 0x282e | lk | - | op12<0x2818; link 3 of [1:0x3837 1:0x1c20 1:0x282d] |  |
| 0x282f | lk | - | op12<0x2819 |  |
| 0x2830 | lk | - | op12<0x2833 |  |
| 0x2831 | lk | - | entry:lk00 evt 14 0x0 |  |
| 0x2832 | lk | - |  |  |
| 0x2833 | lk | - | op12<0x2830; entry:lk15 evt 59 0x10 |  |
| 0x2c00 | lm | 314 | op12<0x2c30; op12<0x300f |  |
| 0x2c01 | lm | 315 | op12<0x2c2f; entry:lm07 evt 1 0x0 |  |
| 0x2c02 | lm | 316 | entry:lm02 evt 1 0x0 |  |
| 0x2c03 | lm | 317 | op7<0x2c48; entry:lm02 evt 52 0xf |  |
| 0x2c04 | lm | 320 | op7<0x2c3e; entry:lm02 evt 2 0x9 |  |
| 0x2c05 | lm | - |  |  |
| 0x2c06 | lm | - |  |  |
| 0x2c07 | lm | - |  |  |
| 0x2c08 | lm | 324 | entry:lm06 evt 1 0x0 |  |
| 0x2c09 | lm | 325 | entry:lm02 evt 3 0x0 |  |
| 0x2c0a | lm | - | op7<0x2c3f; entry:lm02 evt 22 0x9 |  |
| 0x2c0b | lm | - | op12<0x2c32; op7<0x2c3f; entry:lm05 evt 2 0x0 |  |
| 0x2c0c | lm | - | op7<0x2c3f; entry:lm01 evt 1 0x0 |  |
| 0x2c0d | lm | - | entry:lm01 evt 51 0x7 |  |
| 0x2c0e | lm | - | entry:lm00 evt 1 0x0 |  |
| 0x2c0f | lm | - | op12<0x2c34; entry:lm02 evt 5 0x0 |  |
| 0x2c10 | lm | - | op7<0x2c40; entry:lm02 evt 21 0x9 |  |
| 0x2c11 | lm | - | op12<0x2c35; op7<0x2c40; entry:lm03 evt 1 0x0 |  |
| 0x2c12 | lm | - | entry:lm03 evt 53 0x7 |  |
| 0x2c13 | lm | - | op12<0x2c37; entry:lm06 evt 2 0x0 |  |
| 0x2c14 | lm | - | entry:lm02 evt 20 0x9 |  |
| 0x2c15 | lm | - | op12<0x2c38; entry:lm01 evt 2 0x0 |  |
| 0x2c16 | lm | - | entry:lm02 evt 8 0x0 |  |
| 0x2c17 | lm | - | entry:lm07 evt 2 0x0 |  |
| 0x2c18 | lm | - | entry:lm02 evt 9 0x0 |  |
| 0x2c19 | lm | - |  |  |
| 0x2c1a | lm | - | op7<0x2c41; entry:lm06 evt 3 0x0 |  |
| 0x2c1b | lm | - | op7<0x2c41; entry:lm07 evt 3 0x0 |  |
| 0x2c1c | lm | - |  |  |
| 0x2c1d | lm | - | op7<0x2c41; entry:lm05 evt 3 0x0 |  |
| 0x2c1e | lm | - |  |  |
| 0x2c1f | lm | - | op7<0x2c42; entry:lm02 evt 19 0x9 |  |
| 0x2c20 | lm | - | op12<0x2c3b; op7<0x2c42; entry:lm04 evt 2 0x0 |  |
| 0x2c21 | lm | - | op12<0x2c3d; entry:lm04 evt 55 0x7 |  |
| 0x2c22 | lm | 319 | entry:lm02 evt 63 0x7 |  |
| 0x2c23 | lm | 321 | op7<0x2c3e; entry:lm04 evt 1 0x0 |  |
| 0x2c24 | lm | 323 | entry:lm04 evt 64 0x7 |  |
| 0x2c25 | lm | 326 | op12<0x2c31; entry:lm05 evt 1 0x0 |  |
| 0x2c26 | lm | - | op12<0x2c33; exe:atlantica (FUN_14039a9c0) |  |
| 0x2c27 | lm | - | op12<0x2c36; exe:atlantica (FUN_14039a9c0) |  |
| 0x2c28 | lm | - | op12<0x2c39; exe:atlantica (FUN_14039a9c0) |  |
| 0x2c29 | lm | - | op7<0x2c41; entry:lm08 evt 1 0x0 |  |
| 0x2c2a | lm | - | entry:lm09 evt 65 0x7 |  |
| 0x2c2b | lm | - | entry:lm07 evt 4 0x0 |  |
| 0x2c2c | lm | - | op12<0x2c3a; entry:lm02 evt 11 0x0 |  |
| 0x2c2d | lm | - | op12<0x2c3c; exe:atlantica (FUN_14039a9c0) |  |
| 0x2c2e | lm | 0 | op12<0x0800 |  |
| 0x2c2f | lm | 315 | op12<0x2c01 |  |
| 0x2c30 | lm | 314 | op12<0x2c00 |  |
| 0x2c31 | lm | 326 | op12<0x2c25 |  |
| 0x2c32 | lm | - | op12<0x2c0b |  |
| 0x2c33 | lm | - | op12<0x2c26 |  |
| 0x2c34 | lm | - | op12<0x2c0f |  |
| 0x2c35 | lm | - | op12<0x2c11 |  |
| 0x2c36 | lm | - | op12<0x2c27 |  |
| 0x2c37 | lm | - | op12<0x2c13 |  |
| 0x2c38 | lm | - | op12<0x2c15 |  |
| 0x2c39 | lm | - | op12<0x2c28 |  |
| 0x2c3a | lm | - | op12<0x2c2c |  |
| 0x2c3b | lm | - | op12<0x2c20 |  |
| 0x2c3c | lm | - | op12<0x2c2d |  |
| 0x2c3d | lm | - | op12<0x2c21 |  |
| 0x2c3e | lm | - | op7<0x2c04; entry:lm04 evt 64 0x8d; entry:lm04 evt 64 0x8 |  |
| 0x2c3f | lm | - | op7<0x2c0b; entry:lm01 evt 51 0x8d; entry:lm01 evt 51 0x8 |  |
| 0x2c40 | lm | - | op7<0x2c11; entry:lm03 evt 53 0x8d; entry:lm03 evt 53 0x8 |  |
| 0x2c41 | lm | - | op7<0x2c1a; entry:lm09 evt 65 0x8d; entry:lm09 evt 65 0x8 |  |
| 0x2c42 | lm | - | op7<0x2c20; entry:lm04 evt 55 0x8d; entry:lm04 evt 55 0x8 |  |
| 0x2c43 | lm | - |  |  |
| 0x2c44 | lm | - |  |  |
| 0x2c45 | lm | - |  |  |
| 0x2c46 | lm | - |  |  |
| 0x2c47 | lm | - |  |  |
| 0x2c48 | lm | - | op7<0x2c03; entry:lm02 evt 63 0x8d; entry:lm02 evt 63 0x8 |  |
| 0x3000 | dc | 303 | entry:dc04 evt 54 0x0 |  |
| 0x3001 | dc | 303 | op12<0x3000; op12<0x300b |  |
| 0x3002 | dc | 304 | op12<0x3010; entry:dc06 evt 1 0x0 |  |
| 0x3003 | dc | 305 | entry:dc03 evt 1 0x0 |  |
| 0x3004 | dc | 306 | op7<0x3005; entry:dc01 evt 21 0x9; entry:dc01 evt 1 0x9 |  |
| 0x3005 | dc | - | op7<0x3004; entry:dc01 evt 22 0x21 |  |
| 0x3006 | dc | 307 | entry:dc02 evt 1 0x7 | yes |
| 0x3007 | dc | - |  |  |
| 0x3008 | dc | 309 | entry:dc00 evt 1 0x0 |  |
| 0x3009 | dc | 310 | entry:dc00 evt 51 0x7 | yes |
| 0x300a | dc | 311 | entry:dc04 evt 1 0x0 |  |
| 0x300b | dc | 303 | op12<0x3001 |  |
| 0x300c | dc | - | entry:dc04 evt 2 0x0 |  |
| 0x300d | dc | - | entry:dc04 evt 3 0x9 |  |
| 0x300e | dc | 313 | op12<0x341b |  |
| 0x300f | dc | 314 | op12<0x3012; entry:dc05 evt 1 0x0 |  |
| 0x3010 | dc | 304 | op12<0x3002 |  |
| 0x3011 | dc | - | op12<0x1030 |  |
| 0x3012 | dc | 314 | op12<0x300f |  |
| 0x3013 | dc | 0 | op12<0x0800 |  |
| 0x3014 | dc | - |  |  |
| 0x3015 | dc | - |  |  |
| 0x3016 | dc | - |  |  |
| 0x3017 | dc | - |  |  |
| 0x3018 | dc | - |  |  |
| 0x3019 | dc | - |  |  |
| 0x301a | dc | - |  |  |
| 0x301b | dc | - |  |  |
| 0x301c | dc | - |  |  |
| 0x301d | dc | 306 | op12<0x3004 |  |
| 0x301e | dc | 308 | entry:dc02 evt 2 0x1 |  |
| 0x301f | dc | - |  |  |
| 0x3020 | dc | - |  |  |
| 0x3021 | dc | - | entry:dc05 evt 2 0x0 |  |
| 0x3022 | dc | - | entry:dc07 evt 67 0x10 |  |
| 0x3400 | wi | - | op12<0x300d; op12<0x3425 |  |
| 0x3401 | wi | - | op12<0x3426; entry:wi00 evt 1 0x0 |  |
| 0x3402 | wi | - | entry:wi01 evt 1 0x9 |  |
| 0x3403 | wi | - | entry:wi01 evt 58 0x10 |  |
| 0x3404 | wi | - | entry:wi00 evt 2 0x0 |  |
| 0x3405 | wi | - |  |  |
| 0x3406 | wi | - | entry:wi07 evt 57 0x7 |  |
| 0x3407 | wi | - |  |  |
| 0x3408 | wi | - | entry:wi06 evt 56 0x7 |  |
| 0x3409 | wi | - |  |  |
| 0x340a | wi | - | entry:wi04 evt 54 0x7 |  |
| 0x340b | wi | - |  |  |
| 0x340c | wi | - | entry:wi05 evt 55 0x7 |  |
| 0x340d | wi | - | link 1 of [1:0x3406 1:0x3408 1:0x340a 1:0x340c] |  |
| 0x340e | wi | - | link 2 of [1:0x3406 1:0x3408 1:0x340a 1:0x340c] |  |
| 0x340f | wi | - | link 3 of [1:0x3406 1:0x3408 1:0x340a 1:0x340c] |  |
| 0x3410 | wi | - | link 4 of [1:0x3406 1:0x3408 1:0x340a 1:0x340c] |  |
| 0x3411 | wi | - | entry:wi00 evt 3 0x0 |  |
| 0x3412 | wi | - | entry:wi00 evt 4 0x0 |  |
| 0x3413 | wi | - | entry:wi00 evt 5 0x0 |  |
| 0x3414 | wi | - | entry:wi00 evt 6 0x0 |  |
| 0x3415 | wi | - | entry:wi02 evt 1 0x0 |  |
| 0x3416 | wi | - | entry:wi02 evt 52 0x10 |  |
| 0x3417 | wi | - | entry:wi02 evt 2 0x1 |  |
| 0x3418 | wi | - | entry:wi03 evt 1 0x9 |  |
| 0x3419 | wi | - | entry:wi03 evt 53 0x10 |  |
| 0x341a | wi | - | entry:wi02 evt 3 0x0 |  |
| 0x341b | wi | - | op12<0x3427; entry:wi00 evt 7 0x0 |  |
| 0x341c | wi | - | entry:wi07 evt 1 0x0 |  |
| 0x341d | wi | - | entry:wi07 evt 2 0x0 |  |
| 0x341e | wi | - | entry:wi06 evt 1 0x0 |  |
| 0x341f | wi | - | entry:wi06 evt 2 0x0 |  |
| 0x3420 | wi | - | entry:wi04 evt 1 0x0 |  |
| 0x3421 | wi | - | entry:wi04 evt 2 0x0 |  |
| 0x3422 | wi | - | entry:wi05 evt 1 0x0 |  |
| 0x3423 | wi | - | entry:wi05 evt 2 0x0 |  |
| 0x3424 | wi | 0 | op12<0x0800 |  |
| 0x3425 | wi | - | op12<0x3400 |  |
| 0x3426 | wi | - | op12<0x3401 |  |
| 0x3427 | wi | - | op12<0x341b |  |
| 0x3428 | wi | 477 | op12<0x102b; op12<0x3429 |  |
| 0x3429 | wi | 477 | op12<0x3428 |  |
| 0x342a | wi | - | obj:M_EX350_11 0:14 |  |
| 0x3800 | nm | 736 | op12<0x3838; op12<0x401e |  |
| 0x3801 | nm | 755 | op12<0x3835 | yes |
| 0x3802 | nm | 738 | entry:nm02 evt 1 0x0 |  |
| 0x3803 | nm | 739 | entry:nm00 evt 1 0x0 |  |
| 0x3804 | nm | 740 | entry:nm01 evt 1 0x0 |  |
| 0x3805 | nm | 741 | entry:nm00 evt 2 0x0 |  |
| 0x3806 | nm | 742 | entry:nm00 evt 51 0xf; entry:nm00 evt 51 0x7 | yes |
| 0x3807 | nm | 743 | entry:nm02 evt 2 0x0 |  |
| 0x3808 | nm | 744 | entry:nm00 evt 3 0x0 |  |
| 0x3809 | nm | 746 | entry:nm04 evt 2 0x9 |  |
| 0x380a | nm | 747 | entry:nm05 evt 1 0x0 |  |
| 0x380b | nm | 748 | entry:nm06 evt 1 0x0 |  |
| 0x380c | nm | 756 | op12<0x3836; entry:nm01 evt 10 0x0 |  |
| 0x380d | nm | 751 | entry:nm08 evt 1 0x0 |  |
| 0x380e | nm | 752 | entry:nm09 evt 1 0x0 |  |
| 0x380f | nm | 753 | entry:nm06 evt 3 0x0 |  |
| 0x3810 | nm | 755 | entry:nm03 evt 57 0x0 | yes |
| 0x3811 | nm | - |  |  |
| 0x3812 | nm | - | entry:nm03 evt 1 0x0 |  |
| 0x3813 | nm | - | entry:nm03 evt 52 0x10 |  |
| 0x3814 | nm | - | entry:nm04 evt 58 0x0 |  |
| 0x3815 | nm | - | entry:nm02 evt 5 0x0 |  |
| 0x3816 | nm | - | entry:nm09 evt 59 0x0 |  |
| 0x3817 | nm | - | entry:nm05 evt 3 0x0 |  |
| 0x3818 | nm | - | entry:nm09 evt 2 0x0 |  |
| 0x3819 | nm | - | entry:nm09 evt 55 0x10 |  |
| 0x381a | nm | - | op12<0x3834; entry:nm06 evt 5 0x0 |  |
| 0x381b | nm | 749 | entry:nm06 evt 53 0x7 | yes |
| 0x381c | nm | 737 | op12<0x3839; entry:nm04 evt 1 0x0 |  |
| 0x381d | nm | 745 | entry:nm00 evt 4 0x1 |  |
| 0x381e | nm | - |  |  |
| 0x381f | nm | - |  |  |
| 0x3820 | nm | - |  |  |
| 0x3821 | nm | 757 | entry:nm04 evt 10 0x0 |  |
| 0x3822 | nm | - |  |  |
| 0x3823 | nm | 758 | entry:nm08 evt 20 0x0 |  |
| 0x3824 | nm | - |  |  |
| 0x3825 | nm | 759 | entry:nm10 evt 10 0x0 |  |
| 0x3826 | nm | 760 | entry:nm10 evt 62 0x7 | yes |
| 0x3827 | nm | 761 | entry:nm08 evt 10 0x0 |  |
| 0x3828 | nm | 762 | entry:nm00 evt 10 0x0 |  |
| 0x3829 | nm | 763 | entry:nm00 evt 60 0x7 | yes |
| 0x382a | nm | 764 | entry:nm01 evt 11 0x0 |  |
| 0x382b | nm | 765 | entry:nm08 evt 18 0x0 |  |
| 0x382c | nm | 767 | entry:nm10 evt 63 0x7 | yes |
| 0x382d | nm | 768 | entry:nm08 evt 11 0x0 |  |
| 0x382e | nm | 770 | entry:nm06 evt 10 0x0 |  |
| 0x382f | nm | 771 | entry:nm07 evt 10 0x0 |  |
| 0x3830 | nm | 772 | entry:nm07 evt 64 0x10 | yes |
| 0x3831 | nm | 773 | op12<0x3837; entry:nm00 evt 11 0x0 |  |
| 0x3832 | nm | 769 | entry:nm08 evt 17 0x9 |  |
| 0x3833 | nm | 0 | op12<0x0800 |  |
| 0x3834 | nm | - | op12<0x381a |  |
| 0x3835 | nm | 755 | op12<0x3801; link 2 of [1:0x4050 1:0x3834] | yes |
| 0x3836 | nm | 756 | op12<0x380c |  |
| 0x3837 | nm | 773 | op12<0x3831 |  |
| 0x3838 | nm | 736 | op12<0x3800 |  |
| 0x3839 | nm | 737 | op12<0x381c |  |
| 0x383a | nm | 759 | op12<0x381a; load:nm00 btl 60; load:nm07 btl 71; load:nm07 btl 64; load:nm10 btl 62 |  |
| 0x383b | nm | - |  |  |
| 0x383c | nm | 750 | entry:nm06 evt 2 0x1 |  |
| 0x383d | nm | - | op7<0x383e; entry:nm01 evt 2 0x21; entry:nm01 evt 3 0x21 |  |
| 0x383e | nm | - | op7<0x383d; entry:nm01 evt 3 0x0 |  |
| 0x383f | nm | - | obj:M_EX350_02 0:14 |  |
| 0x3c00 | wm | - | op12<0x080f |  |
| 0x3c01 | wm | 187 | op12<0x103d | yes |
| 0x3c02 | wm | 300 | op12<0x2012 |  |
| 0x3c03 | wm | 215 | op12<0x1415 |  |
| 0x3c04 | wm | - |  |  |
| 0x3c05 | wm | 303 | op12<0x3000 |  |
| 0x3c06 | wm | 314 | op12<0x300f |  |
| 0x3c07 | wm | - | op12<0x401e |  |
| 0x3c08 | wm | - | op12<0x381a |  |
| 0x3c09 | wm | 682 | op12<0x1c14 |  |
| 0x3c0a | wm | - |  |  |
| 0x3c0b | wm | - | op12<0x1057 |  |
| 0x3c0c | wm | 564 | op12<0x2023 |  |
| 0x3c0d | wm | - | op12<0x4030 |  |
| 0x3c0e | wm | 773 | op12<0x3831 |  |
| 0x3c0f | wm | - | op12<0x1c3c |  |
| 0x3c10 | wm | - |  |  |
| 0x4000 | ca | 314 | op12<0x300f; op12<0x404b |  |
| 0x4001 | ca | - |  |  |
| 0x4002 | ca | 477 | op12<0x102b; op12<0x404e |  |
| 0x4003 | ca | - |  |  |
| 0x4004 | ca | 327 | op12<0x404c; entry:ca00 evt 1 0x0 |  |
| 0x4005 | ca | 328 | entry:ca01 evt 1 0x0 | yes |
| 0x4006 | ca | 329 | entry:ca01 evt 51 0xf |  |
| 0x4007 | ca | 330 | entry:ca01 evt 52 0xf; entry:ca01 evt 52 0x7 | yes |
| 0x4008 | ca | 332 | entry:ca02 evt 1 0x0 | yes |
| 0x4009 | ca | 333 | entry:ca02 evt 55 0x7 | yes |
| 0x400a | ca | 335 | entry:ca24 evt 84 0x0 | yes |
| 0x400b | ca | 337 | entry:ca23 evt 79 0x0 | yes |
| 0x400c | ca | - |  |  |
| 0x400d | ca | - |  |  |
| 0x400e | ca | - |  |  |
| 0x400f | ca | - |  |  |
| 0x4010 | ca | 342 | entry:ca25 evt 83 0x0 | yes |
| 0x4011 | ca | 343 | entry:ca17 evt 61 0x0 | yes |
| 0x4012 | ca | 344 | entry:ca09 evt 2 0x1 |  |
| 0x4013 | ca | 345 | entry:ca09 evt 59 0x7 | yes |
| 0x4014 | ca | 346 | entry:ca17 evt 1 0x0 | yes |
| 0x4015 | ca | - |  |  |
| 0x4016 | ca | 350 | entry:ca05 evt 1 0x0 | yes |
| 0x4017 | ca | 351 | entry:ca03 evt 3 0x0 | yes |
| 0x4018 | ca | 352 | entry:ca07 evt 58 0x7 | yes |
| 0x4019 | ca | 354 | entry:ca04 evt 2 0x0 | yes |
| 0x401a | ca | 356 | entry:ca03 evt 56 0x7 | yes |
| 0x401b | ca | 357 | entry:ca08 evt 3 0x0 | yes |
| 0x401c | ca | - | entry:ca10 evt 2 0x0 |  |
| 0x401d | ca | - | entry:ca10 evt 60 0x10 |  |
| 0x401e | ca | - | op12<0x404d; entry:ca08 evt 4 0x0 |  |
| 0x401f | ca | 565 | op12<0x404f; entry:ca10 evt 10 0x0 | yes |
| 0x4020 | ca | 566 | entry:ca00 evt 10 0x0 | yes |
| 0x4021 | ca | 567 | entry:ca01 evt 10 0x0 | yes |
| 0x4022 | ca | 568 | entry:ca01 evt 53 0x7 | yes |
| 0x4023 | ca | - |  |  |
| 0x4024 | ca | 570 | entry:ca05 evt 10 0x0 | yes |
| 0x4025 | ca | 571 | entry:ca06 evt 10 0x0 | yes |
| 0x4026 | ca | 572 | entry:ca05 evt 11 0x0 | yes |
| 0x4027 | ca | - |  |  |
| 0x4028 | ca | 575 | entry:ca11 evt 10 0x0 | yes |
| 0x4029 | ca | 576 | entry:ca14 evt 10 0x0 | yes |
| 0x402a | ca | 577 | entry:ca14 evt 62 0x7 | yes |
| 0x402b | ca | 578 | entry:ca05 evt 12 0x0 | yes |
| 0x402c | ca | - |  |  |
| 0x402d | ca | - | entry:ca05 evt 13 0x0 |  |
| 0x402e | ca | - | entry:ca24 evt 82 0x0 |  |
| 0x402f | ca | - | entry:ca01 evt 54 0x10 |  |
| 0x4030 | ca | - | op12<0x4050; entry:ca05 evt 14 0x0 |  |
| 0x4031 | ca | - |  |  |
| 0x4032 | ca | 581 | entry:ca09 btl 22 0x11 |  |
| 0x4033 | ca | - |  |  |
| 0x4034 | ca | 582 | entry:ca10 btl 22 0x11 |  |
| 0x4035 | ca | - |  |  |
| 0x4036 | ca | 583 | entry:ca12 btl 22 0x11 |  |
| 0x4037 | ca | - |  |  |
| 0x4038 | ca | 584 | entry:ca13 btl 22 0x11 |  |
| 0x4039 | ca | - |  |  |
| 0x403a | ca | 585 | entry:ca14 btl 22 0x11 |  |
| 0x403b | ca | - |  |  |
| 0x403c | ca | 586 | entry:ca15 btl 22 0x11 |  |
| 0x403d | ca | - | entry:ca09 btl 22 0x7; entry:ca10 btl 22 0x7; entry:ca12 btl 22 0x7; entry:ca13 btl 22 0x7; entry:ca14 btl 22 0x7; entry:ca15 btl 22 0x7 |  |
| 0x403e | ca | - |  |  |
| 0x403f | ca | - |  |  |
| 0x4040 | ca | - | op7<0x4002; op7<0x4011; op7<0x401e; op7<0x4028; op7<0x4042; op7<0x4043; op7<0x4049; exe:ship stage (FUN_1403a5330) |  |
| 0x4041 | ca | - |  |  |
| 0x4042 | ca | - | op7<0x4002; op7<0x401e; op7<0x4040; op7<0x4043; op7<0x4049; exe:ship stage (FUN_1403a5330) |  |
| 0x4043 | ca | - | op7<0x4002; op7<0x401e; op7<0x4040; op7<0x4042; op7<0x4049; exe:ship stage (FUN_1403a5330) |  |
| 0x4044 | ca | 340 | entry:ca22 evt 1 0x7 | yes |
| 0x4045 | ca | 348 | entry:ca21 evt 2 0x7 | yes |
| 0x4046 | ca | - |  |  |
| 0x4047 | ca | 569 | entry:ca19 evt 10 0x7 | yes |
| 0x4048 | ca | - |  |  |
| 0x4049 | ca | - | op7<0x4002; op7<0x401e; op7<0x4040; op7<0x4042; op7<0x4043; exe:ship stage (FUN_1403a5330) |  |
| 0x404a | ca | 0 | op12<0x0800 |  |
| 0x404b | ca | 314 | op12<0x4000 |  |
| 0x404c | ca | 327 | op12<0x4004 |  |
| 0x404d | ca | - | op12<0x401e |  |
| 0x404e | ca | 477 | op12<0x4002; link 1 of [1:0x1076] |  |
| 0x404f | ca | 565 | op12<0x401f |  |
| 0x4050 | ca | - | op12<0x4030 |  |
| 0x4051 | ca | 331 | entry:ca01 evt 3 0x1 |  |
| 0x4052 | ca | - |  |  |
| 0x4053 | ca | - |  |  |
| 0x4054 | ca | - |  |  |
| 0x4055 | ca | - |  |  |
| 0x4056 | ca | - |  |  |
| 0x4057 | ca | - |  |  |
| 0x4058 | ca | - |  |  |
| 0x4059 | ca | - |  |  |
| 0x405a | ca | - | op12<0x401c; load:ca10 btl 60 |  |
| 0x405b | ca | - | op12<0x401e |  |
| 0x405c | ca | 575 | op12<0x4028; load:ca01 btl 54; load:ca14 btl 62 |  |
| 0x405d | ca | - | op12<0x4030 |  |
| 0x405e | ca | 314 | op12<0x4000; load:ca01 btl 51; load:ca01 btl 52; load:ca02 btl 55 |  |
| 0x405f | ca | 335 | op12<0x400a |  |
| 0x4060 | ca | 342 | op12<0x4010; load:ca07 btl 58; load:ca09 btl 59 |  |
| 0x4061 | ca | 354 | op12<0x4019; load:ca01 btl 53; load:ca03 btl 56; load:ca18 btl 85 |  |
| 0x4062 | ca | 573 | entry:ca18 evt 85 0x10 | yes |
| 0x4063 | ca | 360 | op12<0x109d | yes |
| 0x4064 | ca | - | obj:M_EX350_10 0:14 |  |
| 0x4400 | tr | 409 | op12<0x1045; op12<0x442e |  |
| 0x4401 | tr | 410 | op12<0x442f; entry:tr01 evt 1 0x0 |  |
| 0x4402 | tr | 411 | entry:tr00 evt 1 0x0 | yes |
| 0x4403 | tr | 412 | entry:tr00 evt 2 0x7 | yes |
| 0x4404 | tr | 413 | entry:tr00 evt 3 0x1 |  |
| 0x4405 | tr | 414 | entry:tr01 evt 2 0x9 | yes |
| 0x4406 | tr | 415 | op7<0x4434; entry:tr01 evt 51 0x7 | yes |
| 0x4407 | tr | 416 | entry:tr00 evt 4 0x3c | yes |
| 0x4408 | tr | - |  |  |
| 0x4409 | tr | 422 | entry:tr00 evt 6 0x0 | yes |
| 0x440a | tr | 423 | entry:tr02 evt 1 0x0 | yes |
| 0x440b | tr | - |  |  |
| 0x440c | tr | 426 | entry:tr00 evt 7 0x0 | yes |
| 0x440d | tr | 429 | entry:tr03 evt 1 0x9 |  |
| 0x440e | tr | 430 | entry:tr03 evt 54 0x7 | yes |
| 0x440f | tr | 432 | entry:tr05 evt 1 0x9 |  |
| 0x4410 | tr | 437 | entry:tr04 evt 1 0x0 | yes |
| 0x4411 | tr | 438 | entry:tr04 evt 55 0x10 | yes |
| 0x4412 | tr | 439 | entry:tr05 evt 2 0x0 | yes |
| 0x4413 | tr | 441 | op12<0x4430; entry:tr05 evt 4 0x0 | yes |
| 0x4414 | tr | 609 | op12<0x106e; op12<0x4431 |  |
| 0x4415 | tr | 610 | op12<0x4432; entry:tr01 evt 10 0x0 |  |
| 0x4416 | tr | 611 | entry:tr00 evt 10 0x0 |  |
| 0x4417 | tr | 617 | entry:tr02 evt 10 0x0 |  |
| 0x4418 | tr | 618 | entry:tr02 evt 53 0x7 | yes |
| 0x4419 | tr | 619 | entry:tr00 evt 12 0x0 | yes |
| 0x441a | tr | 620 | entry:tr04 evt 10 0x0 |  |
| 0x441b | tr | 621 | entry:tr04 evt 56 0x1 |  |
| 0x441c | tr | 623 | entry:tr05 evt 10 0x0 |  |
| 0x441d | tr | 627 | entry:tr10 evt 10 0xb |  |
| 0x441e | tr | 628 | entry:tr07 evt 10 0x0 |  |
| 0x441f | tr | 514 | entry:tr07 evt 57 0x7 | yes |
| 0x4420 | tr | 515 | entry:tr08 evt 10 0x0 | yes |
| 0x4421 | tr | 519 | entry:tr09 evt 10 0x0 | yes |
| 0x4422 | tr | 520 | entry:tr09 evt 58 0x10 | yes |
| 0x4423 | tr | 521 | op12<0x4433; entry:tr09 evt 59 0x10 | yes |
| 0x4424 | tr | 421 | op12<0x1017 |  |
| 0x4425 | tr | - |  |  |
| 0x4426 | tr | 440 | entry:tr05 evt 3 0x3c |  |
| 0x4427 | tr | - |  |  |
| 0x4428 | tr | 616 | op12<0x104e |  |
| 0x4429 | tr | 619 | op12<0x108a |  |
| 0x442a | tr | 622 | op12<0x1052 |  |
| 0x442b | tr | 424 | entry:tr02 evt 61 0x7 | yes |
| 0x442c | tr | 425 | entry:tr02 evt 62 0x7 | yes |
| 0x442d | tr | 0 | op12<0x0800 |  |
| 0x442e | tr | 409 | op12<0x4400 |  |
| 0x442f | tr | 410 | op12<0x4401 |  |
| 0x4430 | tr | 441 | op12<0x4413 |  |
| 0x4431 | tr | 609 | op12<0x4414 |  |
| 0x4432 | tr | 610 | op12<0x4415 |  |
| 0x4433 | tr | 521 | op12<0x4423 | yes |
| 0x4434 | tr | - | op7<0x4406; entry:tr01 evt 51 0xf |  |
| 0x4435 | tr | - |  |  |
| 0x4436 | tr | 430 | op12<0x440e | yes |
| 0x4437 | tr | 434 | op12<0x108d; op7<0x4438 |  |
| 0x4438 | tr | 436 | op12<0x108e; op7<0x4437 |  |
| 0x4439 | tr | - |  |  |
| 0x443a | tr | 448 | op12<0x101c |  |
| 0x443b | tr | 651 | op12<0x106d |  |
| 0x4800 | eh | 789 | op12<0x08ca; op12<0x482f |  |
| 0x4801 | eh | - |  |  |
| 0x4802 | eh | - |  |  |
| 0x4803 | eh | - |  |  |
| 0x4804 | eh | 0 | op12<0x0800 |  |
| 0x4805 | eh | 791 | op12<0x4830; entry:eh01 evt 1 0x0 |  |
| 0x4806 | eh | 793 | entry:eh03 evt 1 0x0 |  |
| 0x4807 | eh | 795 | entry:eh21 evt 1 0x0 | yes |
| 0x4808 | eh | - |  |  |
| 0x4809 | eh | 799 | entry:eh03 evt 2 0x0 |  |
| 0x480a | eh | 800 | entry:eh04 evt 1 0x0 |  |
| 0x480b | eh | 801 | entry:eh05 evt 1 0x0 |  |
| 0x480c | eh | 802 | entry:eh04 evt 2 0x0 |  |
| 0x480d | eh | 803 | entry:eh06 evt 1 0x0 |  |
| 0x480e | eh | 804 | entry:eh16 evt 1 0x0 |  |
| 0x480f | eh | 805 | entry:eh10 evt 1 0x9 |  |
| 0x4810 | eh | 806 | entry:eh12 evt 1 0x0 |  |
| 0x4811 | eh | 807 | entry:eh10 evt 2 0x0 |  |
| 0x4812 | eh | 808 | entry:eh10 evt 57 0x10 | yes |
| 0x4813 | eh | 809 | entry:eh18 evt 1 0x0 |  |
| 0x4814 | eh | 810 | entry:eh11 evt 1 0x0 |  |
| 0x4815 | eh | 812 | entry:eh16 evt 2 0x0 |  |
| 0x4816 | eh | 813 | entry:eh14 evt 1 0x0 |  |
| 0x4817 | eh | 814 | entry:eh14 evt 58 0x10 | yes |
| 0x4818 | eh | 815 | entry:eh13 evt 1 0x0 |  |
| 0x4819 | eh | 816 | entry:eh15 evt 1 0x0 |  |
| 0x481a | eh | 817 | entry:eh15 evt 56 0x10 | yes |
| 0x481b | eh | 821 | entry:eh13 evt 2 0x0 |  |
| 0x481c | eh | 822 | entry:eh16 evt 3 0x0 |  |
| 0x481d | eh | 823 | entry:eh04 evt 95 0x0 |  |
| 0x481e | eh | 824 | entry:eh16 evt 5 0x0 |  |
| 0x481f | eh | - |  |  |
| 0x4820 | eh | - |  |  |
| 0x4821 | eh | 825 | entry:eh17 evt 1 0x1 |  |
| 0x4822 | eh | 826 | entry:eh18 evt 2 0x9 |  |
| 0x4823 | eh | 827 | entry:eh19 evt 1 0x0 |  |
| 0x4824 | eh | 828 | entry:eh19 evt 59 0x10 | yes |
| 0x4825 | eh | 829 | entry:eh18 evt 3 0x0 |  |
| 0x4826 | eh | 830 | op7<0x4849; entry:eh18 evt 4 0x9 |  |
| 0x4827 | eh | 831 | op7<0x4849; entry:eh27 evt 94 0x0 |  |
| 0x4828 | eh | - |  |  |
| 0x4829 | eh | 838 | op7<0x4849; entry:eh29 evt 93 0x0 | yes |
| 0x482a | eh | - |  |  |
| 0x482b | eh | - |  |  |
| 0x482c | eh | - |  |  |
| 0x482d | eh | - |  |  |
| 0x482e | eh | - |  |  |
| 0x482f | eh | 789 | op12<0x4800; link 4 of [1:0x200f 1:0x1412 1:0x3837 1:0x1c20] |  |
| 0x4830 | eh | 791 | op12<0x4805 |  |
| 0x4831 | eh | - |  |  |
| 0x4832 | eh | - |  |  |
| 0x4833 | eh | - |  |  |
| 0x4834 | eh | - |  |  |
| 0x4835 | eh | - |  |  |
| 0x4836 | eh | - |  |  |
| 0x4837 | eh | - | op12<0x4848 |  |
| 0x4838 | eh | - |  |  |
| 0x4839 | eh | - |  |  |
| 0x483a | eh | 832 | op7<0x4849; entry:eh27 evt 75 0x1 |  |
| 0x483b | eh | 833 | op7<0x4849; entry:eh28 evt 68 0x52 |  |
| 0x483c | eh | 834 | op7<0x4849; entry:eh26 evt 69 0xf |  |
| 0x483d | eh | 835 | op7<0x4849; entry:eh25 evt 70 0x52 |  |
| 0x483e | eh | 837 | op7<0x4849; entry:eh24 evt 71 0x10 | yes |
| 0x483f | eh | 839 | op7<0x4849; entry:eh22 evt 72 0x10 | yes |
| 0x4840 | eh | 842 | op7<0x4849; entry:eh23 evt 73 0x10 | yes |
| 0x4841 | eh | 844 | op7<0x4849; entry:eh20 evt 74 0x7 | yes |
| 0x4842 | eh | 799 | op12<0x4809 |  |
| 0x4843 | eh | 789 | op12<0x4800; load:eh10 btl 57; load:eh15 btl 56 |  |
| 0x4844 | eh | 824 | op12<0x481e; load:eh23 btl 73; load:eh24 btl 71; load:eh25 btl 70; load:eh26 btl 69; load:eh27 btl 75; load:eh28 btl 68 |  |
| 0x4845 | eh | 842 | op12<0x4840; op7<0x4849; load:eh20 btl 74 | yes |
| 0x4846 | eh | - | op7<0x4847; entry:eh01 evt 22 0x21; entry:eh01 evt 0 0x21; entry:eh04 evt 21 0x21; entry:eh04 evt 22 0x21; entry:eh09 evt 21 0x21; entry:eh09 evt 22 0x21; entry:eh13 evt 21 0x21; entry:eh13 evt 22 0x21; entry:eh13 evt 0 0x21; entry:eh13 evt 19 0x21; entry:eh13 evt 20 0x21; entry:eh18 evt 4 0x21 |  |
| 0x4847 | eh | 792 | op7<0x4846; entry:eh01 evt 22 0x0; entry:eh01 evt 0 0x0; entry:eh04 evt 21 0x0; entry:eh04 evt 22 0x0; entry:eh09 evt 21 0x0; entry:eh09 evt 22 0x0; entry:eh13 evt 21 0x0; entry:eh13 evt 22 0x0; entry:eh13 evt 0 0x0; entry:eh13 evt 19 0x0; entry:eh13 evt 20 0x0; entry:eh18 evt 4 0x0 |  |
| 0x4848 | eh | - | exe:ending (FUN_14039ac40) |  |
| 0x4849 | eh | - | op7<0x4849; exe:ending (FUN_14039ac40) |  |
| 0x484a | eh | - | op7<0x484b; load:eh10 btl 100; entry:eh10 evt 107 0x0; load:eh15 btl 102; entry:eh15 evt 109 0x0 |  |
| 0x484b | eh | - | op7<0x484a; entry:eh10 evt 108 0x0; entry:eh15 evt 110 0x0 |  |
| 0x484c | eh | - | op7<0x484d; load:eh20 btl 98; entry:eh20 evt 105 0x0 |  |
| 0x484d | eh | - | op7<0x484c; entry:eh20 evt 106 0x0 |  |
| 0x484e | eh | - | entry:eh21 evt 99 0x10 |  |
| 0x484f | eh | - | entry:eh10 evt 100 0x10 |  |
| 0x4850 | eh | - | entry:eh15 evt 102 0x10 |  |
| 0x4851 | eh | - | entry:eh14 evt 101 0x10 |  |
| 0x4852 | eh | - | entry:eh20 evt 98 0x7 |  |
| 0x4853 | eh | - | obj:M_EX350_01 0:14 |  |

## World flags (world map events)

| id | step | setters | field |
| --- | --- | --- | --- |
| 0 | 0 | link 0 of [1:0x815]; trigger 0xffffffff |  |
| 1 | 177 | trigger 0x08ad | yes |
| 2 | 187 | trigger 0x105e | yes |
| 19 | 178 | trigger 0x105d |  |
| 20 | - | trigger 0xffffffff |  |
| 21 | - | trigger 0xffffffff |  |
| 58 | 265 | trigger 0x2009 |  |
| 3 | 300 | trigger 0x200b |  |
| 59 | 189 | trigger 0x140d |  |
| 4 | 215 | trigger 0x140f |  |
| 22 | 215 | link 1 of [1:0x200b 1:0x140f]; trigger 0xffffffff |  |
| 27 | - | trigger 0xffffffff |  |
| 60 | 216 | trigger 0x1820 |  |
| 5 | 264 | trigger 0x1822 | yes |
| 24 | 264 | link 2 of [1:0x200b 1:0x140f 1:0x1822]; trigger 0xffffffff | yes |
| 25 | 300 | link 3 of [1:0x200b 1:0x140f 1:0x1822]; trigger 0xffffffff |  |
| 61 | 304 | trigger 0x3010 |  |
| 7 | 314 | trigger 0x3012 |  |
| 29 | - | trigger 0xffffffff |  |
| 31 | - | trigger 0xffffffff |  |
| 62 | 327 | trigger 0x404c |  |
| 8 | - | trigger 0x404d |  |
| 23 | - | trigger 0xffffffff |  |
| 26 | - | trigger 0xffffffff |  |
| 63 | 737 | trigger 0x3839 |  |
| 9 | - | trigger 0x3834 |  |
| 64 | 655 | trigger 0x1c1b |  |
| 10 | 682 | trigger 0x1c1c |  |
| 30 | 682 | link 1 of [1:0x3834 1:0x1c1c]; trigger 0xffffffff |  |
| 220 | - | link 2 of [1:0x3834 1:0x1c1c]; trigger 0xffffffff |  |
| 28 | - | trigger 0xffffffff |  |
| 65 | 687 | trigger 0x282c |  |
| 32 | 711 | trigger 0x282d |  |
| 199 | 712 | trigger 0x08b1 |  |
| 200 | - | trigger 0x08b9 |  |
| 201 | 398 | trigger 0x1075 |  |
| 224 | 409 | trigger 0x442e |  |
| 225 | 410 | trigger 0x442f |  |
| 75 | - | trigger 0xffffffff |  |
| 202 | 477 | trigger 0x1076 |  |
| 203 | - | link 1 of [1:0x1098]; trigger 0xffffffff |  |
| 35 | - | trigger 0xffffffff |  |
| 36 | - | trigger 0xffffffff |  |
| 38 | - | trigger 0xffffffff |  |
| 46 | - | trigger 0xffffffff |  |
| 114 | - | link 2 of [2:0xca 2:0x1d]; trigger 0xffffffff |  |
| 49 | - | trigger 0xffffffff |  |
| 66 | 546 | trigger 0x200c |  |
| 13 | 564 | trigger 0x200f |  |
| 67 | 479 | trigger 0x1411 |  |
| 39 | - | trigger 0x1412 |  |
| 89 | 564 | link 1 of [1:0x200f 1:0x1412]; trigger 0xffffffff |  |
| 90 | - | link 2 of [1:0x200f 1:0x1412]; trigger 0xffffffff |  |
| 68 | 526 | trigger 0x1825 |  |
| 43 | 545 | trigger 0x1826 |  |
| 69 | 565 | trigger 0x404f |  |
| 14 | - | trigger 0x4050 |  |
| 42 | - | trigger 0xffffffff |  |
| 37 | - | trigger 0xffffffff |  |
| 86 | - | link 3 of [2:0xca 2:0xe 2:0x17]; trigger 0xffffffff |  |
| 115 | - | link 3 of [2:0xca 2:0xe 2:0x1a]; trigger 0xffffffff |  |
| 228 | - | link 2 of [1:0x4050 1:0x3839]; trigger 0xffffffff |  |
| 231 | 755 | trigger 0x3835 | yes |
| 70 | 756 | trigger 0x3836 |  |
| 15 | 773 | trigger 0x3837 |  |
| 229 | - | link 2 of [1:0x4050 1:0x1c1b]; trigger 0xffffffff |  |
| 232 | - | trigger 0x1c1d |  |
| 71 | - | trigger 0x1c1e |  |
| 16 | - | trigger 0x1c20 |  |
| 91 | 773 | link 1 of [1:0x3837 1:0x1c20]; trigger 0xffffffff |  |
| 92 | - | link 2 of [1:0x3837 1:0x1c20]; trigger 0xffffffff |  |
| 45 | - | trigger 0xffffffff |  |
| 84 | - | link 3 of [2:0xca 2:0x5c 2:0x1c]; trigger 0xffffffff |  |
| 234 | - | link 3 of [1:0x3837 1:0x1c20 1:0x282c]; trigger 0xffffffff |  |
| 233 | - | trigger 0x282e |  |
| 72 | - | trigger 0x282f |  |
| 50 | - | trigger 0x2830 |  |
| 143 | - | link 2 of [2:0xca 1:0x2c3d]; trigger 0xffffffff |  |
| 226 | 609 | trigger 0x4431 |  |
| 227 | 610 | trigger 0x4432 |  |
| 52 | 521 | trigger 0x4433 | yes |
| 165 | - | trigger 0x2c3d |  |
| 40 | 564 | link 1 of [2:0x59]; trigger 0xffffffff |  |
| 41 | - | link 1 of [2:0x5a]; trigger 0xffffffff |  |
| 83 | - | link 1 of [1:0x4050]; trigger 0xffffffff |  |
| 77 | - | link 2 of [2:0x59 1:0x4050]; trigger 0xffffffff |  |
| 44 | - | link 2 of [2:0x5a 1:0x4050]; trigger 0xffffffff |  |
| 81 | 773 | link 1 of [2:0x5b]; trigger 0xffffffff |  |
| 82 | - | link 1 of [2:0x5c]; trigger 0xffffffff |  |
| 78 | - | link 3 of [2:0x59 1:0x4050 2:0x5b]; trigger 0xffffffff |  |
| 79 | - | link 3 of [2:0x5a 1:0x4050 2:0x5b]; trigger 0xffffffff |  |
| 80 | - | link 3 of [2:0x59 1:0x4050 2:0x5c]; trigger 0xffffffff |  |
| 53 | - | link 3 of [2:0x5a 1:0x4050 2:0x5c]; trigger 0xffffffff |  |
| 116 | - | link 1 of [2:0x29 2:0x53 2:0x4d]; trigger 0xffffffff |  |
| 117 | - | link 1 of [2:0x2c 2:0x52 2:0x4f 2:0x50]; trigger 0xffffffff |  |
| 54 | - | trigger 0xffffffff |  |
| 222 | 773 | trigger 0x08bb |  |
| 223 | 774 | trigger 0x08ee |  |
| 221 | 789 | trigger 0x482f |  |
| 55 | 791 | trigger 0x4830 |  |
| 140 | - | trigger 0xffffffff |  |
| 141 | - | trigger 0xffffffff |  |
| 142 | - | trigger 0xffffffff |  |
| 204 | 314 | link 1 of [3:0x61]; trigger 0xffffffff |  |
| 205 | - | link 1 of [3:0x69]; trigger 0xffffffff |  |
| 206 | 545 | link 1 of [3:0x63]; trigger 0xffffffff |  |
| 207 | - | link 1 of [3:0x64]; trigger 0xffffffff |  |
| 208 | - | link 1 of [3:0x65]; trigger 0xffffffff |  |
| 209 | - | link 1 of [3:0x6a]; trigger 0xffffffff |  |
| 210 | - | link 1 of [3:0x67]; trigger 0xffffffff |  |
| 211 | - | link 1 of [3:0x68]; trigger 0xffffffff |  |
| 212 | - | trigger 0xffffffff; msn:HE_COLOSSEUM 0:19; msn:HE_COLOSSEUM_2 0:19; msn:HE_COLOSSEUM_2_FOG 0:19; msn:HE_COLOSSEUM_3 0:19; msn:HE_COLOSSEUM_6 0:19; msn:HE_COLOSSEUM_6_FOG 0:19; msn:HE_COLOSSEUM_7 0:19; msn:HE_COLOSSEUM_8 0:19; msn:HE_COLOSSEUM_8_CEL 0:19; msn:HE_COLOSSEUM_8_ONLY 0:19; msn:HE_COLOSSEUM_8_PP 0:19; msn:HE_COLOSSEUM_8_TIT 0:19; msn:HE_COL_1_10 0:19; msn:HE_COL_1_8 0:19; msn:HE_COL_2_10 0:19; msn:HE_COL_4_1 0:19; msn:HE_COL_4_10 0:19; msn:HE_COL_4_2 0:19; msn:HE_COL_4_3 0:19; msn:HE_COL_4_4 0:19; msn:HE_COL_4_5 0:19; msn:HE_COL_4_6 0:19; msn:HE_COL_4_7 0:19; msn:HE_COL_4_8 0:19; msn:HE_COL_4_9 0:19; msn:HE_COL_5 0:19; msn:HE_COL_5_10 0:19; msn:HE_COL_5_8 0:19; msn:HE_COL_6_10 0:19; msn:HE_COL_8PP_BOSS 0:19; msn:HE_COL_8TI_BOSS 0:19; msn:HE_COL_8_10 0:19; msn:HE_COL_8_25 0:19; msn:HE_COL_8_30 0:19; msn:HE_COL_8_31 0:19; msn:HE_COL_8_35 0:19; msn:HE_COL_8_40 0:19; msn:HE_COL_8_45 0:19; msn:HE_COL_8_49 0:19; msn:HE_COL_8_5 0:19; msn:HE_COL_8_50 0:19; msn:HE_COL_8_6 0:19 |  |
| 213 | - | trigger 0xffffffff; msn:HE_COLOSSEUM 0:19; msn:HE_COLOSSEUM_2 0:19; msn:HE_COLOSSEUM_2_FOG 0:19; msn:HE_COLOSSEUM_3 0:19; msn:HE_COLOSSEUM_6 0:19; msn:HE_COLOSSEUM_6_FOG 0:19; msn:HE_COLOSSEUM_7 0:19; msn:HE_COLOSSEUM_8 0:19; msn:HE_COLOSSEUM_8_CEL 0:19; msn:HE_COLOSSEUM_8_ONLY 0:19; msn:HE_COLOSSEUM_8_PP 0:19; msn:HE_COLOSSEUM_8_TIT 0:19; msn:HE_COL_1_10 0:19; msn:HE_COL_1_8 0:19; msn:HE_COL_2_10 0:19; msn:HE_COL_4_1 0:19; msn:HE_COL_4_10 0:19; msn:HE_COL_4_2 0:19; msn:HE_COL_4_3 0:19; msn:HE_COL_4_4 0:19; msn:HE_COL_4_5 0:19; msn:HE_COL_4_6 0:19; msn:HE_COL_4_7 0:19; msn:HE_COL_4_8 0:19; msn:HE_COL_4_9 0:19; msn:HE_COL_5 0:19; msn:HE_COL_5_10 0:19; msn:HE_COL_5_8 0:19; msn:HE_COL_6_10 0:19; msn:HE_COL_8PP_BOSS 0:19; msn:HE_COL_8TI_BOSS 0:19; msn:HE_COL_8_10 0:19; msn:HE_COL_8_25 0:19; msn:HE_COL_8_30 0:19; msn:HE_COL_8_31 0:19; msn:HE_COL_8_35 0:19; msn:HE_COL_8_40 0:19; msn:HE_COL_8_45 0:19; msn:HE_COL_8_49 0:19; msn:HE_COL_8_5 0:19; msn:HE_COL_8_50 0:19; msn:HE_COL_8_6 0:19 |  |
| 214 | - | trigger 0xffffffff; msn:HE_COLOSSEUM 0:19; msn:HE_COLOSSEUM_2 0:19; msn:HE_COLOSSEUM_2_FOG 0:19; msn:HE_COLOSSEUM_3 0:19; msn:HE_COLOSSEUM_6 0:19; msn:HE_COLOSSEUM_6_FOG 0:19; msn:HE_COLOSSEUM_7 0:19; msn:HE_COLOSSEUM_8 0:19; msn:HE_COLOSSEUM_8_CEL 0:19; msn:HE_COLOSSEUM_8_ONLY 0:19; msn:HE_COLOSSEUM_8_PP 0:19; msn:HE_COLOSSEUM_8_TIT 0:19; msn:HE_COL_1_10 0:19; msn:HE_COL_1_8 0:19; msn:HE_COL_2_10 0:19; msn:HE_COL_4_1 0:19; msn:HE_COL_4_10 0:19; msn:HE_COL_4_2 0:19; msn:HE_COL_4_3 0:19; msn:HE_COL_4_4 0:19; msn:HE_COL_4_5 0:19; msn:HE_COL_4_6 0:19; msn:HE_COL_4_7 0:19; msn:HE_COL_4_8 0:19; msn:HE_COL_4_9 0:19; msn:HE_COL_5 0:19; msn:HE_COL_5_10 0:19; msn:HE_COL_5_8 0:19; msn:HE_COL_6_10 0:19; msn:HE_COL_8PP_BOSS 0:19; msn:HE_COL_8TI_BOSS 0:19; msn:HE_COL_8_10 0:19; msn:HE_COL_8_25 0:19; msn:HE_COL_8_30 0:19; msn:HE_COL_8_31 0:19; msn:HE_COL_8_35 0:19; msn:HE_COL_8_40 0:19; msn:HE_COL_8_45 0:19; msn:HE_COL_8_49 0:19; msn:HE_COL_8_5 0:19; msn:HE_COL_8_50 0:19; msn:HE_COL_8_6 0:19 |  |
| 215 | - | trigger 0xffffffff; msn:HE_COLOSSEUM 0:19; msn:HE_COLOSSEUM_2 0:19; msn:HE_COLOSSEUM_2_FOG 0:19; msn:HE_COLOSSEUM_3 0:19; msn:HE_COLOSSEUM_6 0:19; msn:HE_COLOSSEUM_6_FOG 0:19; msn:HE_COLOSSEUM_7 0:19; msn:HE_COLOSSEUM_8 0:19; msn:HE_COLOSSEUM_8_CEL 0:19; msn:HE_COLOSSEUM_8_ONLY 0:19; msn:HE_COLOSSEUM_8_PP 0:19; msn:HE_COLOSSEUM_8_TIT 0:19; msn:HE_COL_1_10 0:19; msn:HE_COL_1_8 0:19; msn:HE_COL_2_10 0:19; msn:HE_COL_4_1 0:19; msn:HE_COL_4_10 0:19; msn:HE_COL_4_2 0:19; msn:HE_COL_4_3 0:19; msn:HE_COL_4_4 0:19; msn:HE_COL_4_5 0:19; msn:HE_COL_4_6 0:19; msn:HE_COL_4_7 0:19; msn:HE_COL_4_8 0:19; msn:HE_COL_4_9 0:19; msn:HE_COL_5 0:19; msn:HE_COL_5_10 0:19; msn:HE_COL_5_8 0:19; msn:HE_COL_6_10 0:19; msn:HE_COL_8PP_BOSS 0:19; msn:HE_COL_8TI_BOSS 0:19; msn:HE_COL_8_10 0:19; msn:HE_COL_8_25 0:19; msn:HE_COL_8_30 0:19; msn:HE_COL_8_31 0:19; msn:HE_COL_8_35 0:19; msn:HE_COL_8_40 0:19; msn:HE_COL_8_45 0:19; msn:HE_COL_8_49 0:19; msn:HE_COL_8_5 0:19; msn:HE_COL_8_50 0:19; msn:HE_COL_8_6 0:19 |  |
| 216 | - | trigger 0xffffffff; msn:HE_COLOSSEUM 0:19; msn:HE_COLOSSEUM_2 0:19; msn:HE_COLOSSEUM_2_FOG 0:19; msn:HE_COLOSSEUM_3 0:19; msn:HE_COLOSSEUM_6 0:19; msn:HE_COLOSSEUM_6_FOG 0:19; msn:HE_COLOSSEUM_7 0:19; msn:HE_COLOSSEUM_8 0:19; msn:HE_COLOSSEUM_8_CEL 0:19; msn:HE_COLOSSEUM_8_ONLY 0:19; msn:HE_COLOSSEUM_8_PP 0:19; msn:HE_COLOSSEUM_8_TIT 0:19; msn:HE_COL_1_10 0:19; msn:HE_COL_1_8 0:19; msn:HE_COL_2_10 0:19; msn:HE_COL_4_1 0:19; msn:HE_COL_4_10 0:19; msn:HE_COL_4_2 0:19; msn:HE_COL_4_3 0:19; msn:HE_COL_4_4 0:19; msn:HE_COL_4_5 0:19; msn:HE_COL_4_6 0:19; msn:HE_COL_4_7 0:19; msn:HE_COL_4_8 0:19; msn:HE_COL_4_9 0:19; msn:HE_COL_5 0:19; msn:HE_COL_5_10 0:19; msn:HE_COL_5_8 0:19; msn:HE_COL_6_10 0:19; msn:HE_COL_8PP_BOSS 0:19; msn:HE_COL_8TI_BOSS 0:19; msn:HE_COL_8_10 0:19; msn:HE_COL_8_25 0:19; msn:HE_COL_8_30 0:19; msn:HE_COL_8_31 0:19; msn:HE_COL_8_35 0:19; msn:HE_COL_8_40 0:19; msn:HE_COL_8_45 0:19; msn:HE_COL_8_49 0:19; msn:HE_COL_8_5 0:19; msn:HE_COL_8_50 0:19; msn:HE_COL_8_6 0:19 |  |
| 217 | - | trigger 0xffffffff; msn:HE_COLOSSEUM 0:19; msn:HE_COLOSSEUM_2 0:19; msn:HE_COLOSSEUM_2_FOG 0:19; msn:HE_COLOSSEUM_3 0:19; msn:HE_COLOSSEUM_6 0:19; msn:HE_COLOSSEUM_6_FOG 0:19; msn:HE_COLOSSEUM_7 0:19; msn:HE_COLOSSEUM_8 0:19; msn:HE_COLOSSEUM_8_CEL 0:19; msn:HE_COLOSSEUM_8_ONLY 0:19; msn:HE_COLOSSEUM_8_PP 0:19; msn:HE_COLOSSEUM_8_TIT 0:19; msn:HE_COL_1_10 0:19; msn:HE_COL_1_8 0:19; msn:HE_COL_2_10 0:19; msn:HE_COL_4_1 0:19; msn:HE_COL_4_10 0:19; msn:HE_COL_4_2 0:19; msn:HE_COL_4_3 0:19; msn:HE_COL_4_4 0:19; msn:HE_COL_4_5 0:19; msn:HE_COL_4_6 0:19; msn:HE_COL_4_7 0:19; msn:HE_COL_4_8 0:19; msn:HE_COL_4_9 0:19; msn:HE_COL_5 0:19; msn:HE_COL_5_10 0:19; msn:HE_COL_5_8 0:19; msn:HE_COL_6_10 0:19; msn:HE_COL_8PP_BOSS 0:19; msn:HE_COL_8TI_BOSS 0:19; msn:HE_COL_8_10 0:19; msn:HE_COL_8_25 0:19; msn:HE_COL_8_30 0:19; msn:HE_COL_8_31 0:19; msn:HE_COL_8_35 0:19; msn:HE_COL_8_40 0:19; msn:HE_COL_8_45 0:19; msn:HE_COL_8_49 0:19; msn:HE_COL_8_5 0:19; msn:HE_COL_8_50 0:19; msn:HE_COL_8_6 0:19 |  |
| 218 | - | trigger 0xffffffff; msn:HE_COLOSSEUM 0:19; msn:HE_COLOSSEUM_2 0:19; msn:HE_COLOSSEUM_2_FOG 0:19; msn:HE_COLOSSEUM_3 0:19; msn:HE_COLOSSEUM_6 0:19; msn:HE_COLOSSEUM_6_FOG 0:19; msn:HE_COLOSSEUM_7 0:19; msn:HE_COLOSSEUM_8 0:19; msn:HE_COLOSSEUM_8_CEL 0:19; msn:HE_COLOSSEUM_8_ONLY 0:19; msn:HE_COLOSSEUM_8_PP 0:19; msn:HE_COLOSSEUM_8_TIT 0:19; msn:HE_COL_1_10 0:19; msn:HE_COL_1_8 0:19; msn:HE_COL_2_10 0:19; msn:HE_COL_4_1 0:19; msn:HE_COL_4_10 0:19; msn:HE_COL_4_2 0:19; msn:HE_COL_4_3 0:19; msn:HE_COL_4_4 0:19; msn:HE_COL_4_5 0:19; msn:HE_COL_4_6 0:19; msn:HE_COL_4_7 0:19; msn:HE_COL_4_8 0:19; msn:HE_COL_4_9 0:19; msn:HE_COL_5 0:19; msn:HE_COL_5_10 0:19; msn:HE_COL_5_8 0:19; msn:HE_COL_6_10 0:19; msn:HE_COL_8PP_BOSS 0:19; msn:HE_COL_8TI_BOSS 0:19; msn:HE_COL_8_10 0:19; msn:HE_COL_8_25 0:19; msn:HE_COL_8_30 0:19; msn:HE_COL_8_31 0:19; msn:HE_COL_8_35 0:19; msn:HE_COL_8_40 0:19; msn:HE_COL_8_45 0:19; msn:HE_COL_8_49 0:19; msn:HE_COL_8_5 0:19; msn:HE_COL_8_50 0:19; msn:HE_COL_8_6 0:19 |  |
| 219 | - | trigger 0xffffffff; msn:HE_COLOSSEUM 0:19; msn:HE_COLOSSEUM_2 0:19; msn:HE_COLOSSEUM_2_FOG 0:19; msn:HE_COLOSSEUM_3 0:19; msn:HE_COLOSSEUM_6 0:19; msn:HE_COLOSSEUM_6_FOG 0:19; msn:HE_COLOSSEUM_7 0:19; msn:HE_COLOSSEUM_8 0:19; msn:HE_COLOSSEUM_8_CEL 0:19; msn:HE_COLOSSEUM_8_ONLY 0:19; msn:HE_COLOSSEUM_8_PP 0:19; msn:HE_COLOSSEUM_8_TIT 0:19; msn:HE_COL_1_10 0:19; msn:HE_COL_1_8 0:19; msn:HE_COL_2_10 0:19; msn:HE_COL_4_1 0:19; msn:HE_COL_4_10 0:19; msn:HE_COL_4_2 0:19; msn:HE_COL_4_3 0:19; msn:HE_COL_4_4 0:19; msn:HE_COL_4_5 0:19; msn:HE_COL_4_6 0:19; msn:HE_COL_4_7 0:19; msn:HE_COL_4_8 0:19; msn:HE_COL_4_9 0:19; msn:HE_COL_5 0:19; msn:HE_COL_5_10 0:19; msn:HE_COL_5_8 0:19; msn:HE_COL_6_10 0:19; msn:HE_COL_8PP_BOSS 0:19; msn:HE_COL_8TI_BOSS 0:19; msn:HE_COL_8_10 0:19; msn:HE_COL_8_25 0:19; msn:HE_COL_8_30 0:19; msn:HE_COL_8_31 0:19; msn:HE_COL_8_35 0:19; msn:HE_COL_8_40 0:19; msn:HE_COL_8_45 0:19; msn:HE_COL_8_49 0:19; msn:HE_COL_8_5 0:19; msn:HE_COL_8_50 0:19; msn:HE_COL_8_6 0:19 |  |
| 177 | 632 | trigger 0x1062 |  |
| 178 | 633 | trigger 0x1063 |  |
| 179 | 380 | trigger 0x243d |  |
| 184 | 381 | trigger 0x243c |  |
| 180 | 503 | trigger 0x2440 |  |
| 185 | 504 | trigger 0x243f |  |
| 181 | 647 | trigger 0x2443 |  |
| 186 | 648 | trigger 0x2442 |  |
| 182 | - | trigger 0x2445 |  |
| 187 | - | trigger 0x2444 |  |
| 183 | - | trigger 0x2448 |  |
| 188 | - | trigger 0x2447 |  |
| 189 | 314 | trigger 0x2c30 |  |
| 194 | 315 | trigger 0x2c2f |  |
| 161 | 326 | trigger 0x2c31 |  |
| 190 | - | trigger 0x2c33 |  |
| 195 | - | trigger 0x2c32 |  |
| 162 | - | trigger 0x2c34 |  |
| 191 | - | trigger 0x2c36 |  |
| 196 | - | trigger 0x2c35 |  |
| 163 | - | trigger 0x2c37 |  |
| 192 | - | trigger 0x2c39 |  |
| 197 | - | trigger 0x2c38 |  |
| 164 | - | trigger 0x2c3a |  |
| 193 | - | trigger 0x2c3c |  |
| 198 | - | trigger 0x2c3b |  |
| 236 | 451 | trigger 0x101e |  |
| 237 | 494 | trigger 0x10a3 |  |
| 242 | 848 | trigger 0x0409 |  |
| 243 | - | trigger 0x3022 |  |
| 76 | - | trigger 0xffffffff |  |
| 139 | - | trigger 0xffffffff |  |
