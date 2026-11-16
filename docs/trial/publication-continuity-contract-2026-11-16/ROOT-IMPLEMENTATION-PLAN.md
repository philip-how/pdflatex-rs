# Root decision and staged implementation plan

Designc4deb37a retained2eb5abb5. Rootverified3fresharchivehashes/protectedsourceidentity and read fullCONTRACT plusseams/proofplan. This is unimplementedproposal, no sourceGO/tests. Existingreviewed35b1c2c0/699/0/66/schema33 unchanged. The qualifications below take precedence over ambiguous draft wording.

## Correct the request/ticket model before coding

1. A source request is an explicit coordinator event for EVERY requested revision, including checkpoint-based disk/memory edits that nevercall Session::start. Increment/check epoch first, then mint the token stamped with that NEWepoch and requestedsourceidentity/digest. Do not mint atoldcounterthenincrement. Checkedcounteroverflow refuses/markscontinuityunknown, neverwraps.
2. Immutable checkpoint C is semantic history, NOT current publication permission. Do NOT reject C merelybecause its capture requestepoch is older than latestrequest; that would prevent the required C→E1→E2 reuse. C's owner/document/source-origin scope and capturedprefix/readset still validate. Fresh admission uses an explicit latest-request token plus current verifiedhead, returns a new immutable ticket bound to THATrequest/head/admittedsource. Old running/finished attempt tickets become stale when a newrequest arrives, even same memorybytes; C itself remains potentiallyadmissible. Session::start is a convenience caller of the same request event, not the only revocation seam.
3. Admission must remain read-only with respect to owner/head/request/snapshot/disk. Registration of a newrequest happens explicitly BEFOREadmission; constructing the returnedticket does not advance counters or silentlyadoptstate. Onrefusal ownerstate/durables unchanged except the caller's alreadyacceptedrequest epoch. Requests unrelated to configured document must not ambiguouslyrebindanothernamespace.

## Receipt/world qualifications

Verifiedexactown-write delta includes newlycreatedoutputs, currentregularfilemetadata/bytes, entryspelling/canonicalidentity, singlelinkconditions and exactaffectedbaseline-directory metadata. Do nottrustonly parent(dev,ino) while silentlyadoptingunrelated directoryentries/mtimechanges. Never rescanandadoptwholepostworld. Partialwrite or failedpostreceipt is Unknown evenif lastoperation'ssystemcallreturnedOk; prioroutputsmaybealreadydurable, no before-write-refusalclaim orrollback.

CapturedsemanticRead/SourceOpen/Lookup/Stat/absence facts stayauthoritative. Rebindingchanges physicalpublicationconditions only, no outputbuffers/positions/generations/history. GenericStatcurrentlyovercapturesmtime/inode; preserveit ratherthandeclaring "primitiveonlyusedsize" withouta separateproducerchange. IfLaTeXfixture'soldauxmtime iscaptured, firstgreenmustchoosean honestlystable minimalprobe orrefuse; no receipt/pathwaiver. The absentprefix-opened main.side output provesphysicalrebind withoutsemanticreadabsence. Addsource-request tests for editedadmission WITHOUTSession::start aswellasnewstart; the latteralone misses the realeditor path.

## Staging and build lease

fb0allocationexperiment remains ACTIVEsolecanonicalbuild/timingwriter. No secondbuild/test or maintenancesweep until itscompletion/releaseslot; do notpoll. Stageimplementation onlywhen thatslot isfree. Ifitsmeasuredfeatureisacceptedlater, mergeforward/retestcoherentcombinedsource withoutrewritinghistory; continuityP0 canstayoff edit.rs/linehash seam.

Plan at least11–12h: draftlineitems add to11–11.5h, not8–11. Do notcompressinto remaining00:55window. OneisolatedfeatureWIP, unmerged/defaultoff, acrossallowedpaidwindows. Tonight afterslotfree: P0owner/key/request-token/head/unknown-state+verifiedreceipt producers/exactdelta representation withfocusedpure/producer/failuretests; NO editedpositivecontinuityAPI orbaseline/preflightwaiver yet. Preserve explicitNotReady/failclosed untilfullworld/admission/commitguardintegrationcoherent. CommitunreviewedWIP/source+briefstatus beforepricingbuffer, no finalreview orsupportpromotion.

Nextallowed04window(maxuntil05:45): continueSAMEfeature boundedstage(e.g.receipt integration/tests), notforcedfirstgreen. Next10window: currentworld/fulladmission+guard/ticketchecks/physicalrebind and P0→P1→P2no-resetproof+negativecases. Ifmoreworkremains preserveWIP; neverdropguards tofitwindow. ONEindependentDSpre-review+ownerrepairs/finalfullnative/genuineproofs+rootSolHIGH onlyoncecomplete. No intermediateGO/merge orcorpus/speed/publicAPI claim.

First red tests prove today's LocalBaselineChanged and independently oldabsent→createdpreflight. Full greenrequiresoriginal+2distincteditedrealpublicationssameC/samedirectory/no resets andpre/postadmissiontamper/cachedaux/semanticabsence+metadata/stalerevision/head/partialUnknown+ordinarydisabledpath. Perpassoraclescopiedfromthatpassrealprepassworld intoSEPARATEcontexts. Requirehead/currentrequest tests beforefirstdurablewrite, sourceSHA tiedactualinput notdeclaredbytehashonly. Onecheckpoint/doc/job, single-linkregularcoveredoutputs only; noselector/pool/VFS/daemon/COW/settlernow.

## Build lease released — 2026-11-16T20:48Z

FB0 completed: candidate37581f62/docs4ce1b6d0 finalreviewpending, unmerged. Canonical target now free. P0 foundation starts on stable reviewed trial source35b1c2c0/699, not the candidate. Root can merge an independently approved line feature later and owner can merge forward before coherent integration tests. P0 remains unreviewed WIP with no positive continuity path. Twelfth authorized cache maintenance leaves~3.31GiB free, all164 executable/format hashes unchanged. Confirm headroom before builds and stop before1.5GiB.

## Line-digest source accepted — 2026-11-16T20:57Z

Sol HIGH GO exact4ce1b6d0/source37581f62; merged427fcdd2 with identical crates85cd1530, supplied705/0/66 plus15 independently focused passes. Root closed two nonblocking evidence tooling/packaging issues without production changes. P0 already started on stable699 as intended; do not interrupt current P0 or rebuild solely for this. Merge forward accepted line-digest feature before coherent final integration tests/review. P0 remains sole build writer/unreviewed/default-off, no positive edited continuity path.

## P0 early completion: bounded P1 now — 2026-11-16T21:17Z

P0 source6ec71a0c/docs1880a1e8 completed21:12 (not near end-window). Read ROOT-P0-ASSESSMENT.md, which records activation obligations and supersedes ONLY the earlier scheduling assumption “P0 only tonight / P1 at04.” Continue SAME feature now within remaining allowed window,120–150min cap00:35, no children/review/broad campaign. NotReady remains wherever any admission/runtime/commit/receipt guard incomplete. No intermediate GO/merge or supported positive-only flow. At04/10 continue remaining same-feature work as necessary; all substantive contract/negative proof/finalgate obligations remain.

## P1 complete; bounded P2 proofs now — 2026-11-16T22:04Z

P1 source372f504f/docsb49e34b4 completed22:01, merged forward approved line source, focused tests only, no GO/merge. Smoke uses nofiles and lacks independent per-pass oracles. Continue SAME feature now for proof/negative matrix100–130min cap00:35, no guard/Stat waivers. See compact notes latestP2scope. Independent DSpre-review/finalfullnative/SolHIGH only after coherent proof outcome; no children/fullsuite in P2. Preserve remaining work for04/10 if needed.
