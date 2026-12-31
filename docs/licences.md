# Libraries and their licences

Written by `tools/licences.mjs` from the lock files: 268 libraries, as they are compiled in for Windows.
Do not edit by hand.

## What the licences ask

VodkaDaw itself is under the MIT licence (`LICENSE`). The libraries it is built with are under the licences
below. None of them forbids giving the program away or selling it, and none asks for the program's own source.

- **MIT, ISC, BSD (2 and 3 clause), Zlib, 0BSD, Unlicense, CC0**: free to use in any program. MIT, ISC and BSD
  ask that their copyright line and licence text go along with copies. This file and the lock files name every
  library and version; the texts are in each library's own package.
- **Apache-2.0** (most Rust libraries offer "MIT OR Apache-2.0": either may be chosen, and MIT is chosen here
  where it is offered): like MIT, and in addition a NOTICE file of a library, where there is one, must go along,
  and changed files must say so. No library is changed here.
- **Unicode-3.0, Unicode-DFS-2016**: for the Unicode data tables; the notice goes along, as above.
- **MPL-2.0**: a library under it may be used in a program under another licence. If a file *of that library* is
  changed and given on, the changed file must be offered under MPL-2.0. No such file is changed here.
- **BSL-1.0** (Boost): free to use; the text goes along with copies of the source.
- **WebView2** (the browser part of the window) is not in the installer's source: it is a part of Windows 11, and
  on Windows 10 the installer fetches Microsoft's own runtime, under Microsoft's terms.
- **The singing program** (OpenUtau in the Chiaki build, MIT) and **its voice** (CHiAKi, under its maker's own
  terms; vocoder Apache-2.0) are not in the installer and not in this repository. A person downloads them from their
  maker with a button that names size, source and terms, or points at their own copy. VodkaDaw only starts the
  program. `docs/singer.md` has the terms in short and what was checked.

A release should carry this file. Before one, run `node tools/licences.mjs` again and read the groups at the end
of the list: a licence that is new here (a copyleft one above all) is a decision for a person, not for a script.

<!-- recordings -->
## Recorded instruments

The installer carries 47 instruments made of recordings (`packs/`, format in `docs/packs.md`). The
recordings are not in this repository. `packs/CREDITS.md` names every source and what was changed, and
`packs/licences/` holds the licence texts; both go along in the installer. The program shows who made the
recordings of a sound, the licence and the source where the sound is chosen: under it in the browser on the left,
and under "Sound" on the right for the channel in hand.

**Credit that must be given** (CC-BY-4.0): Alto sax, Baritone sax, Soprano sax, Tenor sax: Music Technology Group, Universitat Pompeu Fabra (recordings); kinwie (trimmed, looped, mapped). Cut, tuned, levelled and looped for VodkaDaw., CC-BY-4.0, MTG Solo Saxophones, https://github.com/sfzinstruments/MTG.SoloSax. Music made with these sounds needs no credit; a copy of the recordings does.

| Recordings by | Licence | Source | Instruments |
|---|---|---|---|
| Music Technology Group, Universitat Pompeu Fabra (recordings); kinwie (trimmed, looped, mapped). Cut, tuned, levelled and looped for VodkaDaw. | CC-BY-4.0 | MTG Solo Saxophones, https://github.com/sfzinstruments/MTG.SoloSax | Alto sax, Baritone sax, Soprano sax, Tenor sax |
| Karoryfer Samples (D. Smolken) | CC0-1.0 | Growlybass, https://github.com/sfzinstruments/karoryfer.growlybass | Electric bass |
| Karoryfer Samples (D. Smolken) | CC0-1.0 | Meatbass, https://github.com/sfzinstruments/karoryfer.meatbass | Double bass, bowed, Upright bass, plucked |
| Karoryfer Samples (D. Smolken) | CC0-1.0 | Shinyguitar, https://github.com/sfzinstruments/karoryfer.shinyguitar | Archtop guitar (acoustic) |
| Karoryfer Samples (recorded by Brian Wood) | CC0-1.0 | Black And Green Guitars, https://github.com/sfzinstruments/karoryfer.black-and-green-guitars | Electric guitar, clean, Electric guitar, short muted notes |
| Karoryfer Samples and bigcat instruments | CC0-1.0 | Karoryfer x bigcat cello, https://github.com/sfzinstruments/karoryfer-bigcat.cello | Cello, Cello, plucked, Cello, short notes |
| roberto@zenvoid.org for the FreePats project | CC0-1.0 | Spanish classical guitar, https://freepats.zenvoid.org/Guitar/acoustic-guitar.html | Nylon guitar |
| the FreePats project | CC0-1.0 | Electric Guitar FSBS (dist2), https://github.com/freepats/electric-guitar-FSBS-dist2 | Electric guitar, distorted |
| Versilian Studios | CC0-1.0 | Versilian Community Sample Library, https://github.com/sgossner/VCSL | Ocarina, Recorder, Recorder, short notes, Tenor sax, short notes |
| Versilian Studios (Sam Gossner) and Ivy Audio (Simon Dalzell) | CC0-1.0 | VSCO 2: Community Edition, https://github.com/sgossner/VSCO-2-CE | Bassoon, Bassoon, short notes, Clarinet, Clarinet, short notes, Double bass, short notes, Double bass, tremolo, Flute, Flute, no vibrato, Flute, short notes, French horn, French horn, short notes, Oboe, Oboe, short notes, Piccolo, String section, String section, plucked, String section, short notes, String section, tremolo, Trombone, Trombone, short notes, Trumpet, Trumpet with mute, Trumpet, short notes, Tuba, Violas (section), Violin, Violin, plucked, Violin, short notes, Violin, tremolo |
<!-- /recordings -->

## By licence

| Licence | Libraries |
|---|---|
| MIT OR Apache-2.0 | 128 |
| MIT | 49 |
| Apache-2.0 OR MIT | 31 |
| Unicode-3.0 | 18 |
| MPL-2.0 | 17 |
| Unlicense OR MIT | 6 |
| Apache-2.0 | 3 |
| MIT OR Zlib OR Apache-2.0 | 2 |
| BSD-3-Clause | 2 |
| Zlib | 2 |
| MIT OR Apache-2.0 OR Zlib | 2 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| Zlib OR Apache-2.0 OR MIT | 1 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 1 |
| BSD-3-Clause AND MIT | 1 |
| BSD-3-Clause OR MIT | 1 |
| Apache-2.0 AND MIT | 1 |
| CC0-1.0 OR MIT-0 OR Apache-2.0 | 1 |
| Apache-2.0  OR  MIT | 1 |

## Every library

### MIT OR Apache-2.0

anyhow 1.0.105, base64 0.23.1, bitflags 2.13.2, block-buffer 0.12.3, bumpalo 3.20.4, camino 1.2.6, cargo-platform 0.3.5, cc 1.16.0, cfg-if 1.0.5, cookie 0.18.4, cpufeatures 0.3.2, crc32fast 1.5.6, crossbeam-channel 0.5.17, crossbeam-utils 0.8.23, crypto-common 0.2.2, dasp_sample 0.11.0, deranged 0.5.9, digest 0.11.3, dirs 7.0.0, dirs-sys 0.5.0, displaydoc 0.2.7, dtoa 1.0.11, dyn-clone 1.0.20, erased-serde 0.4.12, fdeflate 0.3.7, find-msvc-tools 0.1.18, flate2 1.2.0, flate2 1.1.11, form_urlencoded 1.2.3, getrandom 0.3.4, getrandom 0.4.4, glob 0.3.4, hashbrown 0.17.2, hashbrown 0.12.3, heck 0.5.0, html5ever 0.40.1, http 1.6.0, hybrid-array 0.4.16, ident_case 1.0.1, idna 1.1.0, itoa 1.0.19, json-patch 5.0.0, jsonptr 0.8.2, keyboard-types 0.8.3, lazy_static 1.5.1, libc 0.2.192, lock_api 0.4.14, log 0.4.35, markup5ever 0.40.0, mime 0.3.18, num-complex 0.4.6, num-conv 0.2.2, num-traits 0.2.19, parking_lot 0.12.5, parking_lot_core 0.9.12, percent-encoding 2.3.2, png 0.18.1, powerfmt 0.2.1, proc-macro2 1.0.113, proc-macro2 1.0.112, quote 1.0.47, regex 1.13.2, regex-automata 0.4.19, regex-lite 0.1.9, regex-syntax 0.8.12, rustc_version 0.4.1, scopeguard 1.2.0, semver 1.0.28, serde 1.0.230, serde_core 1.0.230, serde_derive 1.0.230, serde_derive_internals 0.29.1, serde_json 1.0.157, serde_repr 0.1.21, serde_spanned 1.1.3, serde_with 3.25.0, serde_with_macros 3.25.0, serde-untagged 0.1.9, serialize-to-javascript 0.1.2, serialize-to-javascript-impl 0.1.2, servo_arc 0.5.0, sha2 0.11.3, shlex 2.0.1, siphasher 1.0.6, smallvec 1.16.7, socket2 0.6.7, stable_deref_trait 1.2.1, string_cache 0.11.0, string_cache_codegen 0.11.2, syn 2.0.119, syn 3.0.11, syn 3.0.10, tendril 0.5.1, thiserror 2.0.24, thiserror-impl 2.0.24, time 0.3.55, time-core 0.1.9, time-macros 0.2.32, toml 1.2.3+spec-1.1.0, toml_datetime 1.1.3+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, toml_writer 1.2.0+spec-1.1.0, tray-icon 0.27.0, typeid 1.0.3, typenum 1.20.1, unicode-segmentation 1.14.0, url 2.5.9, version_check 0.9.5, web_atoms 0.3.0, web-time 1.1.0, windows 0.62.2, windows_x86_64_msvc 0.52.6, windows-collections 0.3.2, windows-core 0.62.2, windows-future 0.3.2, windows-implement 0.60.2, windows-interface 0.59.3, windows-link 0.2.1, windows-link 0.101.0, windows-numerics 0.3.1, windows-result 0.4.1, windows-strings 0.5.1, windows-sys 0.52.0, windows-sys 0.61.2, windows-sys 0.101.0, windows-targets 0.52.6, windows-threading 0.2.1, windows-version 0.1.7

### MIT

bytes 1.12.2, cargo_metadata 0.23.1, cfb 0.14.0, darling 0.24.1, darling_core 0.24.1, darling_macro 0.24.1, derive_more 2.1.1, derive_more-impl 2.1.1, dom_query 0.30.1, embed-resource 3.0.12, extended 0.1.0, ico 0.6.0, infer 0.22.0, midir 0.11.2, mio 1.2.6, new_debug_unreachable 1.0.6, phf 0.14.0, phf_codegen 0.14.0, phf_generator 0.14.0, phf_macros 0.14.0, phf_shared 0.14.0, plist 1.11.0, precomputed-hash 0.1.1, quick-xml 0.42.0, react 19.3.1 (js), react-dom 19.3.1 (js), rfd 0.18.0, scheduler 0.28.0 (js), schemars 0.8.22, schemars_derive 0.8.22, simd-adler32 0.3.10, strsim 0.11.1, synstructure 0.14.0, tauri-winres 0.3.7, tokio 1.55.0, tracing 0.1.45, tracing-attributes 0.1.32, tracing-core 0.1.37, urlpattern 0.6.0, vswhom 0.1.0, vswhom-sys 0.1.3, webview2-com 0.39.1, webview2-com-macros 0.8.1, webview2-com-sys 0.39.1, winnow 1.0.5, winreg 0.56.0, zip 2.6.1, zmij 1.0.23, zustand 5.1.1 (js)

### Apache-2.0 OR MIT

@tauri-apps/api 2.13.0 (js), autocfg 1.5.2, bit-set 0.11.1, bit-vec 0.10.2, cargo_toml 1.0.1, const-oid 0.10.3, ctor 1.0.15, equivalent 1.0.3, fastrand 2.5.0, idna_adapter 1.2.2, indexmap 2.15.0, indexmap 1.9.3, muda 0.22.3, pin-project-lite 0.2.19, rustc-hash 2.1.5, tauri 2.13.1, tauri-build 2.8.1, tauri-codegen 2.8.1, tauri-macros 2.8.1, tauri-plugin 2.8.1, tauri-plugin-dialog 2.9.0, tauri-plugin-fs 2.8.0, tauri-plugin-single-instance 2.5.5, tauri-runtime 2.13.1, tauri-runtime-wry 2.14.0, tauri-utils 2.11.1, utf_types 1.0.0, utf8_iter 1.1.0, uuid 1.30.0, window-vibrancy 0.8.1, wry 0.58.2

### Unicode-3.0

icu_collections 2.4.0, icu_locale_core 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7

### MPL-2.0

cssparser 0.38.0, cssparser-macros 0.7.1, dtoa-short 0.3.5, option-ext 0.2.0, selectors 0.41.0, symphonia 0.6.1, symphonia-bundle-flac 0.6.1, symphonia-bundle-mp3 0.6.1, symphonia-codec-aac 0.6.1, symphonia-codec-pcm 0.6.1, symphonia-codec-vorbis 0.6.1, symphonia-common 0.6.1, symphonia-core 0.6.1, symphonia-format-isomp4 0.6.1, symphonia-format-ogg 0.6.1, symphonia-format-riff 0.6.1, symphonia-metadata 0.6.1

### Unlicense OR MIT

aho-corasick 1.1.5, byteorder 1.5.1, memchr 2.8.4, same-file 1.0.6, walkdir 2.5.1, winapi-util 0.1.11

### Apache-2.0

cpal 0.18.2, tao 0.38.0, zopfli 0.8.4

### MIT OR Zlib OR Apache-2.0

miniz_oxide 0.9.1, miniz_oxide 0.8.9

### BSD-3-Clause

alloc-no-stdlib 3.0.0, alloc-stdlib 0.3.0

### Zlib

foldhash 0.2.0, zlib-rs 0.6.10

### MIT OR Apache-2.0 OR Zlib

raw-window-handle 0.6.2, static_vcruntime 3.0.0

### 0BSD OR MIT OR Apache-2.0

adler2 2.0.1

### Zlib OR Apache-2.0 OR MIT

bytemuck 1.25.2

### (MIT OR Apache-2.0) AND Unicode-3.0

unicode-ident 1.0.27

### BSD-3-Clause AND MIT

brotli 9.1.6

### BSD-3-Clause OR MIT

brotli-decompressor 6.4.2

### Apache-2.0 AND MIT

dpi 0.1.2

### CC0-1.0 OR MIT-0 OR Apache-2.0

dunce 1.0.5

### Apache-2.0  OR  MIT

fnv 1.0.7

## Recordings

The recorded instruments (the packs that `tools/packs/build.py` makes) are cut from these recordings. The packs
are not in the repository; who gives them on gives `CREDITS.md` and the folder `licences/` along, which the
build writes beside them.

- **CC0-1.0**: given to the public domain. Nothing is asked, also not when the packs are given on or sold.
- **CC-BY-4.0** (the four saxophones): free to use, change and give on, also for money, if the credit goes
  along: who made them, the licence, where they come from, and that they were changed. The program shows this
  beside each of these sounds (from `pack.json`), and `CREDITS.md` says it in full. Music made with them needs
  no credit.

| Recordings | By | Licence | Where |
|---|---|---|---|
| Black And Green Guitars | Karoryfer Samples (recorded by Brian Wood) | CC0-1.0 | https://github.com/sfzinstruments/karoryfer.black-and-green-guitars |
| Karoryfer x bigcat cello | Karoryfer Samples and bigcat instruments | CC0-1.0 | https://github.com/sfzinstruments/karoryfer-bigcat.cello |
| Electric Guitar FSBS (dist2) | the FreePats project | CC0-1.0 | https://github.com/freepats/electric-guitar-FSBS-dist2 |
| Growlybass | Karoryfer Samples (D. Smolken) | CC0-1.0 | https://github.com/sfzinstruments/karoryfer.growlybass |
| Meatbass | Karoryfer Samples (D. Smolken) | CC0-1.0 | https://github.com/sfzinstruments/karoryfer.meatbass |
| MTG Solo Saxophones | Music Technology Group, Universitat Pompeu Fabra (recordings); kinwie (trimmed, looped, mapped) | CC-BY-4.0 | https://github.com/sfzinstruments/MTG.SoloSax |
| Spanish classical guitar | roberto@zenvoid.org for the FreePats project | CC0-1.0 | https://freepats.zenvoid.org/Guitar/acoustic-guitar.html |
| Shinyguitar | Karoryfer Samples (D. Smolken) | CC0-1.0 | https://github.com/sfzinstruments/karoryfer.shinyguitar |
| Versilian Community Sample Library | Versilian Studios | CC0-1.0 | https://github.com/sgossner/VCSL |
| VSCO 2: Community Edition | Versilian Studios (Sam Gossner) and Ivy Audio (Simon Dalzell) | CC0-1.0 | https://github.com/sgossner/VSCO-2-CE |

Not used, because their terms do not clearly allow giving the recordings on: the University of Iowa
instrument samples, the Philharmonia samples, Sonatina, Virtual Playing Orchestra and FluidR3.
