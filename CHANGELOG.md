# Changelog

## [0.6.1](https://github.com/jonperron/carbem/compare/0.6.0...0.6.1) (2026-12-19)


### Bug Fixes

* **release:** build aarch64 wheel on native runner, drop -i from sdist ([#38](https://github.com/jonperron/carbem/issues/38)) ([24c734f](https://github.com/jonperron/carbem/commit/24c734fbf44e6efba19a2c135d20969ef3e63810))

## [0.6.0](https://github.com/jonperron/carbem/compare/0.5.2...0.6.0) (2026-12-19)


### Features

* **mcp:** add carbem MCP server ([#34](https://github.com/jonperron/carbem/issues/34)) ([935e2c5](https://github.com/jonperron/carbem/commit/935e2c51ba93808e6b09efe5f355e1d6fb21852a))
* **oci:** add Oracle Cloud Infrastructure carbon emissions provider ([#29](https://github.com/jonperron/carbem/issues/29)) ([62d4115](https://github.com/jonperron/carbem/commit/62d41156132cd66ba1ce5a8c04829108904ec0df))
* **scaleway:** add Scaleway Environmental Footprint provider ([#26](https://github.com/jonperron/carbem/issues/26)) ([f1dc77c](https://github.com/jonperron/carbem/commit/f1dc77c74e7557b2af93cccef0fa0c8d6d7feb08))


### Bug Fixes

* **azure:** fail when any requested subscription is denied ([#31](https://github.com/jonperron/carbem/issues/31)) ([e3e2b23](https://github.com/jonperron/carbem/commit/e3e2b238349479797bdf52ccbfc136b119065e63))
* **client:** carry account labels through with_oci ([#33](https://github.com/jonperron/carbem/issues/33)) ([a937de5](https://github.com/jonperron/carbem/commit/a937de5ba99a09b84c9b60e891259f12621c3586))
* **client:** select provider accounts by label ([#30](https://github.com/jonperron/carbem/issues/30)) ([c0585cd](https://github.com/jonperron/carbem/commit/c0585cd10dcb5d666f5da9be4b72817dc12aad87))
* **ffi:** reject malformed regions/services/resources filters ([#28](https://github.com/jonperron/carbem/issues/28)) ([ab47570](https://github.com/jonperron/carbem/commit/ab475702f550b9c632f9d70e1412979644e49c5d))
* **providers:** redact credentials in Debug and add request timeout ([#27](https://github.com/jonperron/carbem/issues/27)) ([df06dc6](https://github.com/jonperron/carbem/commit/df06dc6207c482140bc591d9293201f5a0c2d78c))
* **release:** bump carbem version in mcp Cargo.lock on release ([#36](https://github.com/jonperron/carbem/issues/36)) ([b71a289](https://github.com/jonperron/carbem/commit/b71a289b60d70e38f4ec13b50f142696861009e1))
* **release:** match carbem entry in mcp Cargo.lock ([#37](https://github.com/jonperron/carbem/issues/37)) ([65ebd3f](https://github.com/jonperron/carbem/commit/65ebd3f35f879cd757186644930864bdab00ed4a))
