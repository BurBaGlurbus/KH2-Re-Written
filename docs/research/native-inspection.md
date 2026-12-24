<h1 align="center">Bounded static native research</h1>

<p align="center">
  <b>Reading native code in the executable, statically and from a running game, within strict limits.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="package-inspection.md">Packages</a> ·
  <a href="image-inspection.md">Images</a> ·
  <a href="model-inspection.md">Models</a> ·
  <a href="managed-inspection.md">Managed code</a> ·
  <b>Native code</b> ·
  <a href="../../tools/README.md">Tools</a>
</p>

<details>
<summary><b>On this page</b></summary>

- [Setting up the engine](#setting-up-the-engine)
- [Check the reader first](#check-the-reader-first)
- [Inspecting the executable](#inspecting-the-executable)
- [Shared modules (T045)](#shared-modules-t045)
- [Live code boundaries (T046)](#live-code-boundaries-t046)
- [Memory inspection (T047)](#memory-inspection-t047)
- [Live reference slots (T048)](#live-reference-slots-t048)
- [Indirect chains (T049)](#indirect-chains-t049)
- [Destination functions (T050)](#destination-functions-t050)
- [Following branches and pointers](#following-branches-and-pointers)
- [How a run is isolated](#how-a-run-is-isolated)
- [Related records](#related-records)

</details>

The selected Steam executable contains native code and CLR metadata. T010's ILSpy path remains the metadata authority. Native research uses a separately qualified direct Ghidra engine; this does not route a mixed image through REA's native-only Windows P0 admission or qualify gameplay.

## Setting up the engine

Pinned engine: [Ghidra 12.1.4 official release](https://github.com/NationalSecurityAgency/ghidra/releases/tag/Ghidra_12.1.4_build), revision `8b6bbb857accdfa20dc5b2f5dea471178c2e9fbc`, distribution `ghidra_12.1.4_PUBLIC_20260921.zip`. Published SHA-256: `ddac49f903da9d5bac833e5cc79395098b9c33cfd3279be5f31bd00387d2d4db`; the downloaded archive matches.

The Apache-2.0 root license, bundled licenses and SBOM remain with the external tool. A full transitive distribution audit is unfinished. No Ghidra code or binary is linked into the Rust product.

The [pinned application properties](https://github.com/NationalSecurityAgency/ghidra/blob/Ghidra_12.1.4_build/Ghidra/application.properties) require Java 21 or later with no configured maximum. Actual qualification used full JDK 26.0.2.1 x64, MSVC 14.29 and the shipped Windows native decompiler. This is tested host compatibility, not a general promise for other versions. No JDK update or paid tool is required.

Put the archive in `<private-tool-directory>/ghidra_12.1.4_PUBLIC_20260921.zip`; extract it into `<private-tool-directory>/distribution/ghidra_12.1.4_PUBLIC/`. Each launcher invocation verifies the archive digest and eight core installed components against their archive entries, including the decompiler executable, x86 language and Windows compiler specification. Other bundled files and host libraries are not independently attested by that core comparison.

## Check the reader first

Run the authored oracle first, using an existing empty private directory under `%LOCALAPPDATA%/KH2FinalRewrite/research/`:

```powershell
pwsh -NoProfile -File tools/Verify-NativeReader.ps1 `
  -ToolDirectory '<private-tool-directory>' -JavaHome '<full-jdk-root>' `
  -CompilerDirectory '<msvc-host-x64-target-x64-bin-directory>' `
  -InstallRoot '<selected-steam-install-root>' `
  -OutputDirectory '<new-private-conformance-directory>'
```

The two-method fixture is compiled without CRT imports/entry point, statically decompiled, then recompiled. Recompilation supplies the authored fixture's known global initializer and scalar typedefs explicitly. Twenty-two finite comparisons check the original binary, recovered binary and authored expected outputs, including unsigned boundaries. Only authored binaries are loaded/executed. Neither the fixture nor these finite cases represents KH2 rules or whole-decompiler correctness.

## Inspecting the executable

Native selection JSON binds `executable_sha256` and selects one to eight `methods`, each with `rva`, `file_offset`, `prefix_size` (1–64) and `prefix_sha256`. Steam input additionally requires the managed inventory's `source_content_identity` and the exact native MethodDef `token` on each row. All values come from private source-hashed observations. Prefix length verifies an entry span, not function length. Use the current oracle and T010 inventory:

```powershell
pwsh -NoProfile -File tools/Invoke-NativeReader.ps1 `
  -ToolDirectory '<private-tool-directory>' -JavaHome '<full-jdk-root>' `
  -InstallRoot '<selected-steam-install-root>' `
  -InputFile '<selected-steam-install-root>/KINGDOM HEARTS II FINAL MIX.exe' `
  -SelectionPath '<private-native-selection.json>' `
  -ManagedInventory '<private-managed-inspection>/inventory.json' `
  -ConformanceReceipt '<private-conformance-directory>/conformance.json' `
  -OutputDirectory '<new-private-native-output-directory>'
```

The KH2 path admits bound native MethodDefs or source-proven direct branches with the current authored-fixture/tool/host receipt. A separate shared-module path admits only the observed collection-parent executable or shared Steam DLL, never another collection game.

Private authored fixtures can use the generic reader path without that prior receipt, to bootstrap the oracle. This developer path validates the selected executable and links the earlier candidate commitment; it does not freshly scan all packages or label any build supported.

## Shared modules (T045)

For an observed shared module, pass `-SourceManifest '<fresh-private-selected-source-manifest>'` and `-RuntimeModuleInventory '<private-OS-module-file-inventory>'` instead of `-ManagedInventory`. The source manifest must retain quarantine, bind the same canonical root and recompute the complete thirteen-file candidate commitment.

The runtime inventory must declare OS module metadata without code-memory reads or target writes, and every observed record for the selected shared filename must match its current size/hash. Receipts fingerprint both inputs. These are file/provenance observations, not vendor authenticity or loaded-image identity; separately record any later code-memory inspection. Run a fresh full source scan before the research session.

Shared selections admit one to eight `kind: pe_export` rows with an exact `export_name`, `export_ordinal` and the ordinary RVA/file/prefix fields. The launcher resolves that name/ordinal from current raw PE bytes, rejects absent/ambiguous/forwarded exports and invalid spans, requires native PE32+ without a CLR header, and retains the same engine/oracle/output boundaries.

It does not admit arbitrary shared addresses, parent branch follow-ups or executable snapshots through the authored-fixture route. `tools/Verify-NativeSharedModules.ps1` exercises generated records/bytes only; T045 also qualifies the complete route with an authored DLL and five pre-engine rejections.

[T045](../tasks/T045-shared-runtime-interfaces.md) preserves failed parent export decoding and independently agrees on all eight raw prefixes. Read-only, source/process-bound observations subsequently find all eight live prefixes different from those file bytes; two finite memory observations agree exactly.

The cause, complete loaded image, live interface semantics and active calls remain unqualified. Its shared initialization export qualifies only a two-instruction thunk: expanded decompiler output is not independently verified initialization logic.

## Live code boundaries (T046)

[T046](../tasks/T046-live-code-boundaries.md) qualifies a separate bounded AMD64 exception-record inspection helper, not a new engine admission route. `Get-NativeRuntimeFunctionRecords` checks at most 4,096 sorted twelve-byte triples, mapped unwind headers and unique raw executable ranges within the declared image.

Its narrow profile rejects unmapped/ambiguous/unaligned records; it does not parse unwind operations or resolve chained ranges. The [pinned Microsoft exception documentation](https://github.com/MicrosoftDocs/cpp-docs/blob/e61067551f92a1c7beaad20c04b9f5ccfd2b5dd6/docs/build/exception-handling-x64.md) defines image-relative start/end/unwind fields and chaining.

A declared range is not proof of a complete logical function, calling convention, semantic behavior or active caller. Missing records remain unknown.

`ReadOnlyRangeProbe.cs` uses only `PROCESS_VM_READ | PROCESS_QUERY_INFORMATION`, bounded reads of 1–4,096 bytes and x64 memory queries. Callers must freshly validate the selected source, bind current module file/PID/start/base/size before and after observation, admit only selected spans and record provenance privately.

`RequireImageRegion` requires committed readable image pages from the same allocation, rejects guard pages and additionally requires executable protection for code. The [pinned query contract](https://github.com/MicrosoftDocs/sdk-api/blob/d43984d7c322f7d7d35704d6d1ad36dc3539703b/sdk-api-src/content/memoryapi/nf-memoryapi-virtualqueryex.md) and [structure layout](https://github.com/MicrosoftDocs/sdk-api/blob/0797841e74f7d55cba99a08948b601604799ef07/sdk-api-src/content/winnt/ns-winnt-memory_basic_information.md) are checked against local SDK compilation and own allocated synthetic bytes.

Query metadata is not loaded-image identity: modified copy-on-write image pages can still report `MEM_IMAGE`. No target write, injection, debugger attachment or protection change occurs.

Run `tools/Verify-NativeRuntimeFunctions.ps1` for 17 generated metadata controls and `tools/Verify-ReadOnlyRangeProbe.ps1` for 23 own-memory/query/range controls. T046 independently matches all 68 actual parent triples; two complete live tables equal the file.

Seven of eight selected exports have declared ranges, totaling 545 code bytes: complete repeated reads agree, each range differs from its file bytes, and their first 32 bytes agree with T045. The eighth has no declared range and receives no inferred full-body capture.

These observations remain non-atomic. Code snapshots are proprietary private evidence; they are not admitted via the authored-fixture route. A separately qualified memory inspection profile is required before native-engine interpretation.

## Memory inspection (T047)

[T047](../tasks/T047-memory-inspection-profile.md) supplies that separate profile. `NativeRangeEngine.ps1` and `NativeMemorySelected.java` import a single private 1–4,096-byte raw range at an explicit address using the [pinned BinaryLoader](https://github.com/NationalSecurityAgency/ghidra/blob/8b6bbb857accdfa20dc5b2f5dea471178c2e9fbc/Ghidra/Features/Base/src/main/java/ghidra/app/util/opinion/BinaryLoader.java).

The script verifies the complete import, exactly one mapped block, physical byte offsets and x64 Windows language/compiler specification. [Restricted disassembly](https://github.com/NationalSecurityAgency/ghidra/blob/8b6bbb857accdfa20dc5b2f5dea471178c2e9fbc/Ghidra/Features/Base/src/main/java/ghidra/app/cmd/disassemble/DisassembleCommand.java) is limited to that block with incremental analysis disabled; no auto-analysis or additional memory/library import occurs.

At most 256 instructions and 30 seconds of decompilation are allowed. The explicit range supplies an inspection function body, not proof of complete logical boundaries. Undecoded bytes are counted; outside data/call references stay unmapped, and pseudocode warnings remain visible. The low-level helper establishes isolated inspection only, never source admission.

Run `Verify-NativeMemoryReader.ps1` with a freshly qualified private authored PE oracle directory plus the same tool/JDK/compiler/source/output arguments. It extracts only the known authored transform, decompiles/recompiles it at two addresses and checks 22 finite behavior cases; authored RIP-read/outside-call controls verify references without mapping target data; a truncated entry rejects without a report/receipt.

Four independently decoded authored validation surrogates additionally check instruction boundaries/bytes. No game bytes are executed. This qualification requires a fresh receipt after engine/script/helper/JDK/core changes.

For actual snapshots use `Invoke-NativeMemoryReader.ps1 -ToolDirectory '<pinned-tool-root>' -JavaHome '<full-jdk-root>' -InstallRoot '<selected-steam-root>' -SourceManifest '<private-selected-source-manifest>' -CaptureDirectory '<private-T046-compatible-capture-directory>' -ConformanceReceipt '<private-memory-oracle-conformance.json>' -OutputDirectory '<fresh-empty-private-directory>'`. The admission path recomputes the candidate commitment, checks current parent file/exports/declared records and complete captured repeats, verifies the current oracle/tool/host identities, binds PID/start/path/base/size, and performs its own fresh thirteen-file source scan before code reads.

It compares the current complete live exception table and each selected code range with the capture before/after engine inspection, verifies the actual engine input hash, and rechecks the final process/file binding. Receipts fingerprint inputs/helpers/scanner and explicitly retain quarantine, non-atomic scope, absent full-image identity and unverified active callers.

Exact timestamp text is retained with PowerShell's `ConvertFrom-Json -DateKind String`; T047 tests PowerShell 7.6.5. Seven altered source/oracle/process/range/capture cases reject before scanner/engine output.

T047 admits seven current ranges and independently matches all **139 instructions / 545 bytes**, with zero uninterpreted bytes in this finite selection. Independent dumpbin uses a private disassembly-only surrogate: current source metadata plus the observed base and the seven captured spans.

Four authored controls qualify this validation construction. It is never executed, sent to the PE/native engine or represented as a complete live image. Complete listing agreement does not validate every pseudocode operation, inferred ABI, outside value or indirect destination.

Source static decoding retains its historical FAIL; one export remains unbounded. Next qualify live data/destination observations before assigning interface behavior or game rules.

## Live reference slots (T048)

[T048](../tasks/T048-live-reference-slots.md) qualifies `NativeRipReads.ps1` with 23 generated controls. Its narrow complete-instruction profile admits only selected RIP-relative MOV/MOVSX/CMP reads and `FF 15` call slots; it computes signed displacement from the end of the entire instruction, including an immediate suffix, and checks 1/4/8-byte target spans against the image.

Stores, LEA address literals, register-indirect accesses, other prefixes and unqualified forms stay outside this read profile. The [pinned x86 language source](https://github.com/NationalSecurityAgency/ghidra/blob/8b6bbb857accdfa20dc5b2f5dea471178c2e9fbc/Ghidra/Processors/x86/data/languages/ia.sinc) and independent dumpbin operand targets/widths agree for all 19 selected reads.

With fresh source/process/code/table validation, T048 reads twelve parent-image spans twice: 81 bytes per pass cover 76 unique physical bytes because the 8/4/1-byte observations overlap. Complete repeats agree; every span differs from its raw file value. Three nonzero 64-bit candidates map to executable image regions, four to committed private allocations and two retain query error 87; the other three spans are scalar bytes.

A 64-bit value is not automatically a pointer. Destination metadata is queried without reading destination bytes, walking objects or executing a call. Stable module catalogs and current file metadata link all three call-slot values to exact named, nonforwarded export addresses corresponding to the parent's imports; a second reader independently matches the export RVAs/ordinals.

This is finite address/metadata linkage, not destination code identity, ABI, object semantics, active calls or complete dependency closure.

## Indirect chains (T049)

[T049](../tasks/T049-live-indirect-chain.md) separately qualifies `NativeIndirectChain.ps1` with 44 generated/own-memory controls. Its closed operand profile recognizes the selected RCX-based load into RAX and RAX-based displaced indirect-jump slot; checked signed arithmetic and explicit committed readable private/image-region admission precede reads.

The prior image-only guard stays unchanged. Only a chain supported by the captured instructions is followed: cached root, first word, then one displaced eight-byte slot. Two before/after passes independently agree on twelve complete byte views and three address edges, covering 24 selected bytes with 96 total chain bytes.

The final value maps to executable memory in `steamclient64.dll`; destination code remains unread. Current source/process/code/table and module catalogs bind the observation, with target-file metadata recorded privately. This does not establish a class/vtable, interface ABI, complete loaded identity, executed call or game behavior. The three other private candidates and fallback path remain outside this selection.

## Destination functions (T050)

[T050](../tasks/T050-destination-function-metadata.md) qualifies a separate pure `NativeFunctionTable.cs` selector with 27 generated controls for up to 131,072 AMD64 records; the earlier helper/profile is unchanged. It checks the complete table before returning unique containment or an explicit missing selection.

Current source/process/parent bytes/chain/module/file bind two complete destination tables; all 91,057 records and 1,092,684 table bytes agree independently with the file and repeated live samples. No record covers the observed target, so no declared destination code range is admitted.

Two complete live headers repeat exactly but whole-header/file equality remains FAIL: four differing bytes lie entirely within ImageBase, whose observed value equals the mapped base; every other header byte agrees independently. This measured field relationship does not identify a transformation cause or establish full loaded identity.

Destination code/ABI/behavior remain unqualified. Further client-code research needs a gameplay/input reason and separate bounded admission; return to KH2 callsites/update-loop evidence while retaining this missing-range finding.

## Following branches and pointers

To follow an instruction recorded in a prior qualified native run, pass `-ParentNativeDirectory '<private-parent-run>'` and a selection row with `kind: direct_branch`, `parent_report_sha256`, `parent_function_rva` and `instruction_rva`, plus the ordinary target `rva`, `file_offset`, prefix size/hash. The parent receipt/report must match current input, native reader, engine/core components, Java, import profile and PE mappings.

The caller must occur uniquely in the selected parent body's listing. The launcher checks its complete five-byte span against the current physical source and admits only `E8`/`E9` rel32 CALL/JMP; it computes the target from the signed displacement and validates the target's PE mapping.

These encodings/relative semantics agree with the [pinned x86 language source](https://github.com/NationalSecurityAgency/ghidra/blob/8b6bbb857accdfa20dc5b2f5dea471178c2e9fbc/Ghidra/Processors/x86/data/languages/ia.sinc) and independent installed-source disassembly. It does not choose an address from pseudocode text.

Indirect calls, imports, unresolved targets and other encodings remain unqualified by this route. New receipts retain the parent report hash and branch-helper hash.

For a bounded static indirect observation, use `kind: static_pointer` with the same parent fields and target prefix, plus `slot_rva`, `slot_file_offset` and `slot_sha256`. Only unprefixed six-byte `FF 15`/`FF 25` RIP-relative CALL/JMP instructions are admitted.

The launcher validates the complete recorded instruction, decodes the signed slot displacement, checks all eight slot bytes against the selection and subtracts the independently parsed preferred image base from the file pointer. The candidate must map to executable bytes in the native reader.

A receipt counts these leads explicitly; **this observes a file pointer, not a live destination**. Imports, register-indirect calls, other encodings, out-of-image values and runtime rebinding remain unresolved. The encoding/relative semantics are checked against the same pinned language source and independent installed disassembly.

Run `pwsh -NoProfile -File tools/Verify-NativeBranches.ps1` for 23 generated synthetic direct/indirect branch and mapping checks. T014 additionally exercised the selected-source admission path with generated authored fixture bytes: five invalid parent/target cases rejected before engine launch and one valid case reached the bounded reader.

T015 adds four invalid indirect slot/target cases and a positive generated admission fixture. Mocked parent/inventory records are explicit test objects; these tests do not fabricate source support or actual game metadata.

## How a run is isolated

The launcher uses the official Java bootstrap with private settings/cache/temp directories, `PeLoader`, `x86:LE:64:default`, Windows compiler specification, CLR parsing disabled, external library loading/linking disabled, ordinal lookup disabled and no auto-analysis. T013 found that the loader's default ordinal lookup still read external library metadata despite disabling library imports.

The [pinned ordinal-support loader](https://github.com/NationalSecurityAgency/ghidra/blob/8b6bbb857accdfa20dc5b2f5dea471178c2e9fbc/Ghidra/Features/Base/src/main/java/ghidra/app/util/opinion/AbstractOrdinalSupportLoader.java) supplies the separate `-loader-ordinalLookup false` option. Receipts identify `native_pe_no_cli_no_ordinal_lookup_v1`; Steam research rejects an oracle with a different/missing profile or stale reader hash. Run a new authored oracle after reader/profile changes.

Its default read-only import saves no project. Optional `-PreservePrivateProject` retains `projects/SelectedNative.gpr` and its `.rep` database under the same guarded private output directory; the receipt records this choice and requires both outputs. This database contains proprietary derived bytes and must remain outside Git, backups of repository code and distribution. The installed input stays read-only in both modes.

The imported base must match independently parsed PE headers. No target is executed. Prefix and instruction bytes are checked against the source snapshot and physical PE offsets; findings are bounded to 4,096 body bytes, 256 instructions and 30 seconds of decompilation per selection. Imported parsing/disassembly time is not a strict total wall-clock deadline. A function estimate is not proof of all call paths, calling convention or live behavior.

Loader-declared functions can lack instructions or have a one-byte placeholder body. The reader now disassembles a missing entry, recomputes the declared body through the pinned engine's `CreateFunctionCmd.fixupFunctionBody`, and rejects any instruction that extends outside it.

Limits are applied after reconstruction. The authored declared-entry regression reproduces the old failure and checks the fixed body; the current 22-case behavior oracle also passes. Decompiler output can incorporate tail-call flow beyond the independently checked listing; it is a lead, not proof that every displayed operation has been verified. T013 independently compares two startup-related listings and rechecks both earlier getters.

The report contains proprietary pseudocode/disassembly and must remain private. Headless script failures can return process exit zero; the wrapper also requires the bound report before producing a PASS receipt. Failed runs can leave private logs/caches or partial outputs; preserve them and retry in a fresh directory. See [T011](../tasks/T011-native-reader.md) for qualification, rejected initial CLR import, independent instruction checks and uncertainty.

## Related records

For the separately qualified pinned MCP bridge, prepared-project routing and explicit close procedure, see [bridge inspection](bridge-inspection.md) and [T012](../tasks/T012-bridge-qualification.md). Engine qualification alone does not establish bridge compatibility.

See [T013](../tasks/T013-startup-path.md) for the PE/CLR entry distinction, loader isolation, body reconstruction and finite independent startup evidence. Actual startup ordering, game initialization and active callers remain unqualified.

[T014](../tasks/T014-startup-followup.md) follows two proven direct branches beyond the CLR MethodDef list and independently checks the startup worker and its call target. A mutable indirect-call slot is retained as a static lead; its file value does not establish a live destination.

[T015](../tasks/T015-static-indirect-entry.md) qualifies that static-slot route and independently checks its application entry candidate. Recorded global operands/direct branches guide subsequent initialization research without establishing ownership or live execution.

[T016](../tasks/T016-initialization-preflight.md) independently checks three initialization listings and links an incoming object's field initialization/global assignment to the earlier getter. Nested calls may change the field before assignment. Language strings/interface ABI, final values and executed behavior remain unqualified; no product rule is derived from this static relationship.
