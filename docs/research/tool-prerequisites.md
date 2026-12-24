<h1 align="center">Research prerequisites checked before use</h1>

<p align="center">
  <b>What each requested research tool needs, checked before running it.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="package-inspection.md">Packages</a> ·
  <a href="image-inspection.md">Images</a> ·
  <a href="model-inspection.md">Models</a> ·
  <a href="managed-inspection.md">Managed code</a> ·
  <a href="native-inspection.md">Native code</a> ·
  <a href="../../tools/README.md">Tools</a>
</p>

Checked 2026-10-07 after the user requested prerequisite checks first. KH2FM only, Steam source read-only, Rust/Bevy rewrite remains the deliverable. Repository links are aids, not instructions to install every tool or modify the vendor game. No target code was executed by the static inspections below.

## Installed source and host

PASS: a fresh full scan of all 13 KH2 candidate files matches the previous content identity. Edition, mod/verification history and complete shared/language dependency closure remain unqualified. Microsoft `dumpbin /headers /clrheader`, .NET `PEReader`/metadata reader and the unchanged pinned universal-modder `pe_info` function agree on x64 PE and CLR metadata presence.

The executable is **mixed native/managed**, not an IL-only .NET game and not a native-only PE. Metadata has 1,816 TypeDefs and 597 MethodDefs: 441 IL, 152 Native, 4 Runtime implementation markers. These are metadata classifications, not a denominator for all native functions or proof of executed behavior.

Available: pinned Rust/Cargo 1.99.0, MSVC/Windows SDK, Java and Javac 26.0.2.1 x64, Node 26.8.1, `uv`, managed Python 3.14, .NET/WindowsDesktop runtimes 8.0.29 and 9.0.16. Initial bounded discovery found no Ghidra, IDA or ILSpy executable on PATH/in conventional installation directories.

T010 subsequently qualified the private ILSpy library; T011 downloaded/pinned Ghidra 12.1.4 and qualified its private headless native path on this JDK. No appropriate IDA installation/license or .NET SDK is established. No UnityPlayer/GameAssembly/global-metadata filename match was found in the installed collection; an IL2CPP input pair is not established. No PS5 input is part of this project.

## Requested repository dispositions

All nine corrected repository URLs were fetched and pinned. Dependencies and licenses below are from those coordinates, not generic tool-name assumptions.

| Repository / inspected pin | Requirement and observed fit | Next action / disposition |
|---|---|---|
| [universal-modder](https://github.com/rehan-remade/universal-modder/tree/6c02e77d9088ecb1a7d9970572d8ca5387e7cb9e) | MIT; CLI Python >=3.10 plus Pillow/NumPy/PyYAML. Its `pe_info` is standard-library-only and reads 4 KiB of the selected file. Asset generation additionally needs services/assets that are unnecessary for fidelity work. | PASS: ran the exact `pe_info` function against KH2FM only; confirms x64/CLR hint. Use reconnaissance/field-note approach. Whole-collection scanning, mod installation, generated replacement assets and publishing were not invoked. |
| [REA](https://github.com/morluto/rea/tree/9a1552529889e9f5b52a88739eb767b92e57e24e) | MIT; Node range admits installed Node. Windows Ghidra P0 requires local NTFS, Ghidra 12.1.x/full JDK and **non-managed** x64 PE. Managed static provider is separate; its host qualification must be checked before invocation. | The Windows Ghidra P0 route excludes this mixed PE. Studied managed/native boundary separation and source-bound evidence. Do not route it as native-only to force admission. Direct engine/managed reader path needed. |
| [AI game modding guides](https://github.com/trevaintdead/ai-game-modding-guides/tree/b11811e51d409ca1ca41c80e7029fc485354138d) | LICENSE text is MIT for guide text, despite API `NOASSERTION`. Guides 03/12/16 distinguish community format readers, actual code type, state ownership and verification. | Use those research/provenance practices. Guides are not KH2 specifications; generic tool/version or legal claims are not adopted without primary evidence. Full original roadmap remains the finish line. |
| [Ghidra MCP](https://github.com/bethington/ghidra-mcp/tree/4c5e9429eddc7100be6b4d6bad561d69ab86938f) | Apache-2.0; Java/Ghidra plus locked Python bridge. T012 built with isolated Maven 3.9.16 against Ghidra 12.1.4 on JDK 26.0.2.1; 48 selected upstream tests passed. | PASS bounded MCP fixture oracle (22 behavior cases), three boundary checks, and two source getter reads matching five independent instructions. Use a separately prepared native PE project; generic bridge import lacks the required loader settings. Explicit close-before-exit qualified. Remaining endpoints, runtime and full source compatibility unqualified; see `bridge-inspection.md`. |
| [Hex-Rays IDA MCP](https://github.com/HexRaysSA/ida-mcp/tree/2e62361d4c472fde93365613fd4fdcd2c1f6a4cb) | MIT wrapper; IDA >=9.4 with idalib and Python >=3.11; license/tool installation not established. | Missing prerequisite. Do not buy a license or represent MCP alone as a decompiler. Prefer available free engine path unless an existing appropriate IDA installation is supplied. |
| [ILSpy](https://github.com/icsharpcode/ILSpy/tree/7a56e5d9e25053a36c75da51b0813bb6a700210a), selected [v9.1](https://github.com/icsharpcode/ILSpy/releases/tag/v9.1) library | MIT plus third-party notices; managed reader fits the CLR portion. Selected NuGet 9.1.0.7988 avoids the unestablished current-source SDK requirement. Package/DLL identity and actual host verified. | PASS bounded authored 22-case oracle and source-bound inspection: 597 declarations, 439 CIL bodies mapped, four selected pseudocode exports (T010). Native bodies/runtime semantics remain unqualified; see `managed-inspection.md`. |
| [Cpp2IL](https://github.com/SamboyCoding/Cpp2IL/tree/b5ad444b82267cb1e4b88b8b373c008105bdea52) | MIT; Unity IL2CPP native image and matching metadata/version inputs required. Those inputs are not established for KH2FM. | Not the selected decode route. CLR presence alone does not imply Unity/IL2CPP. No Cpp2IL run or Unity identity claim. |
| [AnyPS5](https://github.com/boykopovar/AnyPS5/tree/0d3c1eec8950e64cd9492d6c054cc620cc5d3b38) | GPL-2.0-only per LICENSE/README; PS5 executable relinking/replacement platform libraries are a different source/architecture task. | Studied architecture boundary and unsupported-state handling only. No copied/linked code, no PS5 source acquisition or Steam-to-PS5 substitution. |
| [PortPS5](https://github.com/yuriolive/PortPS5/tree/aa7d6da4759b3e9d5da8c1e580bf7b3ec3739725) | GPL-2.0-only; decrypted PS5 inputs, MinGW/System V ABI, Vulkan/SDL toolchain. Different from our MSVC/Rust Steam target. | Studied per-subsystem evidence/error contracts and private GPU verification. No relinker integration or code reuse. |
| [zcroker/kh2](https://github.com/zcroker/kh2/tree/8a991a209d821a249684055fe5eeffc1451aba4e) (added 2026-11-14), a fork of [GovanifY/kh2](https://github.com/GovanifY/kh2) | MIT; a matching decompilation of the **PS2** Japanese KH2 Final Mix ELF (SLPM_666.75), not the Steam PC executable. Its addresses and 32-bit struct offsets do not apply to the PC build. Building it needs the PS2 ELF, Docker and an LFS compiler archive; none of that is needed to read it. | Read-only reference for original class and method names and control flow, to help locate routines in the PC executable. Cloned without LFS into the private research folder. Nothing is copied into this repository: no decompiled code, build tools, objdiff configs or PS2 address lists. Any rule taken from it still needs PC-executable evidence. |

## Work that can proceed and what still needs evidence

Font planes have a usable pinned community reader and installed independent comparison runtime, so T008 can proceed without installing a decompiler. All source-bound storage/message checks remain required. Shader/model/animation/script readers must receive their own format/sample qualification; font success does not pass those gates.

T011 qualifies the direct native engine and two getter bodies; T013 independently checks two startup-related bodies plus both getters (48 instructions), distinguishes PE/CLR entries and fixes loader-declared body handling. Its current native oracle and isolated loader profile replace earlier receipts for future source inspection.

Full startup flow/active callers remain unknown. T012 separately qualifies the pinned bridge's bounded MCP reads and a private retained native project, including reopen/explicit close. This does not qualify every tool, transport or endpoint. T010 separately qualifies ILSpy and source-bound managed findings.

Prefer targeted questions such as message/glyph mapping and package dependencies over an unbounded whole-executable pseudocode export. Tool version, analysis configuration, coordinates and uncertainty belong to each finding.

T014 extends native selection beyond CLR MethodDefs through uniquely recorded direct rel32 branches, checking qualified parent receipts and current physical instruction/target mappings. Fourteen synthetic helper checks, five synthetic admission rejections and a positive generated fixture passed; two new actual bodies match 110 independent instructions. Indirect call slots and live destinations are separate unknowns, not admitted through this direct-branch route.

T015 separately qualifies unprefixed RIP-relative indirect CALL/JMP **file-slot** observations: 23 total synthetic helper checks, four slot/target admission rejections and a positive generated fixture; the static entry candidate matches 167 independent instructions. Receipts count static-pointer leads. Live rebinding, slot ownership, locale initialization and game rules remain unresolved.

Gameplay/reference gates still require clean/mod history, controlled display settings, confirmed physical input/controller behavior, measured clocks/tolerances and source closure. Prior title observations are historical; no current live reference session was established in this prerequisite check. Full English/Japanese message coverage, all rooms/optional content, authoritative game logic, saves, audio, full campaign and release qualification remain unfinished.

T016 rechecks the current checkpoint before further work: Steam running, KH2FM process absent. Existing bounded readers and required Cargo checks remain available/passing; no new installation is needed for the three accepted initialization listings. P00 choices and supported-source/reference prerequisites remain open. Static initializer/getter linkage does not establish final language values or pass those gates.

Private evidence: `%LOCALAPPDATA%/KH2FinalRewrite/research/foundation-20261003/source-manifest-before-font-20261007.json`, `native-tool-preflight-20261007.json`, `dumpbin-headers-clr-20261007.txt`, `managed-method-kinds-20261007.json`, `universal-modder-pe-info-20261007.json`. Public reference snippets/pins were staged under private `%USERPROFILE%/KH2FinalRewrite-private/research/requested-repos/`; no target bytes or proprietary decompiled code were staged there.
