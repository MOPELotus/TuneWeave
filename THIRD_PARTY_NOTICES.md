# Third-party notices

TuneWeave is an independent Rust implementation informed by the public protocol
research and implementations listed below. Source snapshots are recorded so
future ports can be audited precisely.

## NeteaseCloudMusicApiEnhanced/api-enhanced

- Source: https://github.com/NeteaseCloudMusicApiEnhanced/api-enhanced
- Reviewed commit: `8f4873f2e2f677153d398a62d9ca0e3826c3f86d`
- Additional reviewed commit: `a8c781fd64faab17fedfd46e0615a2609307f163`
  (`module/record_recent_song.js`, `module/record_recent_album.js`,
  `module/record_recent_playlist.js`; recent-history WeAPI endpoint/limit behavior).
- Additional reviewed commit: `984cc021b8598cf94c22134f32a8426887fb2de7`
  (CSR XEAPI and NEAPI wire/configuration format research; independently implemented
  with bounded parsing and authenticated response validation).
- Additional reviewed commit: `d89fc6033b9b7e98658195f1e1df2e5ce055343c`
  (protocol evidence for the recommendation dislike list, podcast category tree,
  and collected podcast activity feed).
- Additional reviewed proposal: [PR #317](https://github.com/NeteaseCloudMusicApiEnhanced/api-enhanced/pull/317)
  at `264d201957a18a67a72ec6bb8d119f7f5ec7162f` (padded URL-safe encoding
  of the anonymous registration digest, independently verified).
- License: MIT
- Used for: NetEase Cloud Music request protocols, endpoint behavior, response
  normalization, and authentication flow research.

## MFC-Creations/NeteaseCloudMusicApi

- Source: https://github.com/MFC-Creations/NeteaseCloudMusicApi
- Reviewed commit: `eca6c3f427c17b8841ba12b72e832ce7324d9af5`
- Additional reviewed commit: `9140952dd469dbd3a8d1979fc3ea03bb3582eb9c`
  (annual report paths and optional XEAPI device fields).
- Additional reviewed proposal: [PR #22](https://github.com/MFC-Creations/NeteaseCloudMusicApi/pull/22)
  (offline playlist entries and entrance, `f38ef4b28c2df129606615472f5c8ba2f5d9c426`).
- License: MIT
- Used for: PC search chart directory and detail request behavior, verified
  against the official service.

## MOPELotus/Lotus-ReFactor

- Source: https://github.com/MOPELotus/Lotus-ReFactor
- Reviewed commit: `8d6ad59ca754a8055711c0b05c0e602442d406fe`
- License: Lotus-ReFactor Source-Available Proprietary License
- Used for: NetEase Music Partner request logic and implementation details.
- Authorization: MOPELotus states that they contributed 100% of
  Lotus-ReFactor and explicitly authorizes TuneWeave to reference and reuse its
  logic and implementation. The public Lotus-ReFactor license is still recorded
  here accurately for third-party readers.

## L-1124/QQMusicApi

- Source: https://github.com/L-1124/QQMusicApi
- Reviewed commit: `873255f2774361ac97366bd89a14b8ed9d230aae`
- Additional reviewed commit: `27861e51432ea6b6e88dc35c4e8c8e239c0339e8`
  (Android profile/QIMEI/GetSession, artist filters, and read-only sound-power
  endpoint facts; independently validated against official services).
- Additional reviewed commit: `c046788dd1f11daacc74da487cbbf1bcd8ac6f33`
  (playlist write type mapping and complete-order request behavior).
- Additional reviewed PR: [#314](https://github.com/L-1124/QQMusicApi/pull/314)
  (empty collection response samples).
- License: GNU General Public License v3.0 or later
- Used for: QQ Music CGI request, authentication, catalog, playlist, lyric,
  media MID, file naming, VKey, and CDN behavior research.

QQMusicApi remains under GPL-3.0-or-later. TuneWeave does not copy, translate,
link, bundle, or redistribute its source code; the Rust implementation is an
independent implementation of observed request and response behavior.

## MakcRe/KuGouMusicApi

- Source: https://github.com/MakcRe/KuGouMusicApi
- Reviewed commit: `62ac8e2f209438d5d480a1dc9dd78b50a52b5748`
- Additional reviewed commit: `ea838d367cd13650920448e4777c52fabbbc72f3`
  (artist, album, comment, recommendation and favorite category queries).
- Additional reviewed proposal: [PR #315](https://github.com/MakcRe/KuGouMusicApi/pull/315)
  (monthly and annual report endpoints, `da33ef0c4723e9f2b25c0af2443eec3ce2bf6330`).
- License: MIT
- Used for: KuGou request signing, device identity, authentication, catalog,
  lyric, playlist, and media URL behavior research.

## Domdkw/miguMusic-api-enhanced

- Source: https://github.com/Domdkw/miguMusic-api-enhanced
- Reviewed commit: `fbb0121d0c23088c74d63bc95a005c6fada413c1`
- Additional reviewed commit: `931e874149bdb38a266bd45035a716206cb8cbf9`
  (mobile chart catalogue endpoint, verified against the official service).
- Additional reviewed commit: `c21cc3cbd2fe039f92e3516bf225349c8a9e15fb`
  (playlist square recommendation endpoint).
- Additional reviewed commit: `83a76cfe14e6c93a9eba5915b505add4fc4f545d`
  (PC artist and album searches, curated playlists and cloud listing).
- License: Apache License 2.0
- Used for: Migu catalog, login, PACM token, resource identity, entitlement,
  and media URL behavior research.

## qyhqiu/kuwoMusicApi

- Source: https://github.com/qyhqiu/kuwoMusicApi
- Reviewed commit: `e8e720b90b4d7e3052078a3380906f2b3349e388`
- License: Apache License 2.0. The README does not declare an alternative;
  `package.json` contains stale ISC metadata and is not treated as overriding
  the root license.
- Used for: historical Kuwo endpoint inventory, legacy response fields, and
  project-scope research. Current endpoint usability is determined from the
  official website and client rather than this snapshot.

## guohuiyuan/music-lib

- Source: https://github.com/guohuiyuan/music-lib
- Reviewed commit: `b299302e3163765d3efcc9df592700b41867c3d8`
- Additional reviewed commit: `6353508e84cd357b5bc3acf32d95a16e01bbe20c`
  (Soda chart identifiers and discovery sub-channel protocol facts).
- Additional reviewed commit: `6bd415678fd363d7e2811b92cef79aebd9c77f35`
  (KuGou public playlist links and pagination, QQ Music release date fields).
- License: GNU Affero General Public License v3.0
- Used for: Kuwo lyric, album, playlist, and field-model research, plus Soda
  Music share, `track_v2`, lyric, catalog, entitlement, and session research.

TuneWeave does not copy, translate, link, bundle, or redistribute music-lib
source. Its AGPL-3.0 implementation is used only to identify protocol facts
that are independently validated against official services and reimplemented
under TuneWeave's architecture.

## sodahub-org/libresoda

- Source: https://github.com/sodahub-org/libresoda
- Reviewed commit: `719a6f4e993f72e49d8514b2b2a4c1153c5e5719`
- Additional reviewed commit: `32fe0f9a95a51bcdf1c35576ecaf8aa5a786039b`
  (media sample allocation and signer response validation research).
- Additional reviewed commit: `b60422e7f49b28ba9d9851e73aa92d79661d9c72`
  (bounded remote signing retry research; independently implemented for the
  TuneWeave signing protocol without retrying platform business requests).
- Additional reviewed commit: `bf5834e754bc64fcec48e45abce53419b1936e02`
  (instrumental track metadata and optional vocal field behavior).
- License: GNU Affero General Public License v3.0
- Used for: identifying official Soda recent-playback and music-wall endpoint
  contracts, independently tested against official services.

TuneWeave does not copy, translate, link, bundle, or redistribute libresoda
source. Its implementation uses independently verified protocol facts and
TuneWeave's existing account isolation, credential lifecycle, and transport.

## UnblockNeteaseMusic/server

- Source: https://github.com/UnblockNeteaseMusic/server
- Reviewed commit: `39e21bfb4b7581f39785b190aeced201d23f0d41`
- License: GNU Lesser General Public License v3.0 only
- Used for: Kuwo mobile playback, `convert_url2`, DES protocol, and bounded
  fallback behavior research. Historical search endpoints are not treated as
  a current protocol baseline.

TuneWeave does not link or redistribute this LGPL-3.0-only implementation.
The Rust provider independently implements only protocol behavior verified
against current official Kuwo services.

## CharlesPikachu/musicdl

- Source: https://github.com/CharlesPikachu/musicdl
- Reviewed commit: `fddc02586c7b212f1dc705847ead43660d65a91b`
- License: PolyForm Noncommercial License 1.0.0
- Used for: candidate official Kuwo and Soda Music endpoints, media fields,
  quality tiers, share-page parsing, and lyric-flow research.

Only official-service protocol leads are considered. TuneWeave does not copy,
translate, bundle, or redistribute musicdl, and never adopts the project's
third-party hosted parser fallbacks.

## listen1/listen1-api

- Source: https://github.com/listen1/listen1-api
- Reviewed commit: `aa4b9d34aad577a254a70b2754415adcbb17294d`
- License: MIT
- Used for: historical Kuwo capability inventory, media URL categories, and
  Listen1 data-model research. The snapshot is not evidence that an endpoint
  remains usable.

## SaKongA/PopDownloader

- Source: https://github.com/SaKongA/PopDownloader
- Reviewed commit: `8e48fd1d01b7d3d4262149863818ae15ee7e3bc9`
- License: ISC is declared in `package.json`; the reviewed snapshot does not
  contain a root license text.
- Used for: Soda Music login transactions, account data, created and saved
  playlists, entitlement fields, media download, and local decryption research.

The snapshot is research-only. TuneWeave does not copy, translate, bundle, or
redistribute its source, and independently verifies official platform behavior.

## 520Qiuyu/qishuiMusicAnalysis

- Source: https://github.com/520Qiuyu/qishuiMusicAnalysis
- Reviewed commit: `b8f4e4f00be7c77ae6d12ca94d849c7f534cd3a9`
- License: no license file or license declaration was present in the reviewed
  snapshot.
- Used for: manual research into the Soda Music PC `track_v2` request shape,
  device identity, Cookie, `x-helios`, `x-medusa`, and response fields.

Because no license is granted, TuneWeave does not copy, translate, modify,
bundle, redistribute, or otherwise reuse this project's source. It is only an
index of protocol questions to validate independently against official traffic.

## baizeyv/SodaDownloader

- Source: https://github.com/baizeyv/SodaDownloader
- Reviewed commit: `893b49c35b7e11ada029e78782092f2553904281`
- License: MIT
- Used for: Soda Music share links, `aid` and session behavior, media quality
  selection, download flow, and encrypted-media interoperability research.

## naiyQAQ/qishui-decrypt

- Source: https://github.com/naiyQAQ/qishui-decrypt
- Reviewed commit: `d360c20a697f9988c6b567c924af5b9784d18390`
- License: MIT
- Used for: Soda Music `spade_a` key derivation, MP4 `senc` parsing, AES-CTR
  behavior, and FLAC/AAC/MP4 container reconstruction research.

Any future Rust implementation must independently enforce MP4 box bounds,
input/output limits, authorization boundaries, and real-media validation. CENC
handling must not be used to bypass membership or purchase restrictions.

## MOPELotus/BBDown

- Source: https://github.com/MOPELotus/BBDown
- Reviewed commit: `259a5558cee0a349a7ebb60bd31e40c88e5bc1ed`
- License: MIT
- Used for: Bilibili identifier parsing, metadata, multipart video, DASH audio
  and video track, authentication, and request header behavior research.

## bilibili-plugins/bilibili-api-collect

- Source: https://github.com/bilibili-plugins/bilibili-api-collect
- Reviewed commit: `cfc5fddcc8a94b74d91970bb5b4eaeb349addc47`
- License: Creative Commons Attribution-NonCommercial 4.0 International
- Used for: Bilibili public protocol documentation research, including account,
  user-space collection/season, favorites-folder, catalog, and write behavior.

The documentation remains under CC BY-NC 4.0. TuneWeave does not copy, bundle,
or redistribute its text or source; the Rust implementation independently
implements the documented request and response protocol.

## TuneWeave license texts

TuneWeave is available under either MIT or Apache-2.0 at the user's option.
The choice is summarized in `LICENSE`; complete texts are in `LICENSE-MIT` and
`LICENSE-APACHE`. Required third-party notices are retained under `licenses/`.
