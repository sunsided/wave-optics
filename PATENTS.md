# Patent screening

Last review: 2026-12-12. This is an engineering screening, not legal advice and not a freedom-to-operate analysis. The licenses of this crate grant no rights to third-party patents.

## Status values

| Status | Meaning |
|---|---|
| Classical | Established method published before 2000. Preliminary screening required |
| Review required | More recent method. Targeted patent screening required before publication |
| Screened | Documented searches, relevant claims assessed, no blocking claims identified |
| On hold | Potentially applicable claims identified or unresolved |

No status means "patent-free". Nobody can guarantee that.

## Methods in this crate

| Method | Published | Status | Estimated exposure |
|---|---|---|---|
| Fresnel and Fraunhofer diffraction | textbook theory | Classical, preliminary screening | Low |
| Angular spectrum | textbook theory | Classical, preliminary screening | Low |

The classical methods were published decades ago, so a patent on the methods themselves would have expired or lack novelty. Newer patents can still cover specific combinations and devices that use them.

## Excluded

| Method | Published | Status | Reason |
|---|---|---|---|
| Band-limited angular spectrum | 2009, [doi:10.1364/OE.17.019662](https://doi.org/10.1364/OE.17.019662) | **Review required** | No patent on the method found, but no documented database search either. A patent filed at publication would run until about 2029 or 2030; this is a hypothetical horizon |

Excluded methods are not in the published code, not even behind a Cargo feature, because a feature flag would still publish them.

## Scope limits

The crate offers propagation as a generic numerical operator. It contains no hologram computation, no display or spatial light modulator control, and no complete imaging system.

## Patents looked at

Data from Google Patents on 2026-12-12. Its status and expiry dates are estimates. The independent claims of US11137719B2 were read, and the first claim of the other.

| Patent | Owner | Estimated expiry | Relation |
|---|---|---|---|
| [US11137719B2](https://patents.google.com/patent/US11137719B2/en) | University of North Carolina at Chapel Hill | 2039-12-11 | Cites the band-limited method as published work. Claim 1 covers computing a hologram by optimization with Wirtinger derivatives, and showing it on a spatial light modulator. Claim 2 names angular spectrum, Fourier, Fraunhofer and Fresnel models as the propagation step. Claim 27 covers software on a storage medium for the same steps. All three independent claims (1, 14, 27) include configuring and illuminating a spatial light modulator |
| [EP3783443B1](https://patents.google.com/patent/EP3783443B1/en) | Himax Display | 2040-06-04 | Cites the band-limited method as published work. Claim 1 covers a holographic display system that combines angular spectrum and Fresnel propagation |

Both claim holographic displays, not propagation as such. Using this crate to build such a display is a different question.

## Searches

- Done: two web searches, for the method with its authors and for patents of K. Matsushima. No patent on the method was found. His known patents are about hologram displays, judging by their titles.
- Second-hand: an external search report from 2026-12-12 says that Espacenet, the EPO register, the USPTO, Patentscope and J-PlatPat were searched by inventor, applicant and keyword, without finding a patent on any method listed here. It contains no queries or hit lists, and some of its claim descriptions were wrong when checked against the patents. It therefore supports the statuses here but does not justify "Screened".
- Not done: a documented search in Espacenet, DPMAregister and J-PlatPat, by inventor, applicant (Kansai University, Chiba University) and claim terms.
