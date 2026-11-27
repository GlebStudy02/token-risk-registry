# Среда стенда и установленные инструменты

Обновлено: 2026-11-27.

## Сервер стенда

- ОС: Ubuntu 24.04.5 LTS (`6.8.0-151-generic`, x86_64)
- Ресурсы: 4 vCPU, 8 ГБ RAM, 80 ГБ диск

## Установленные системные пакеты

Команда:
```bash
apt-get update && apt-get install -y build-essential pkg-config libssl-dev libudev-dev python3-venv python3-pip pipx ca-certificates unzip git curl jq
```

## Инструменты этапа 1 (EVM / Solidity)

| Инструмент | Версия | Команда установки | Примечание |
| --- | --- | --- | --- |
| Foundry (`forge`, `anvil`, `cast`, `chisel`) | `forge Version: 1.10.1` | `curl -L https://foundry.paradigm.xyz \| bash && ~/.foundry/bin/foundryup` | Поддерживает хардфорки `osaka` и `amsterdam` |
| `solc` (через `solc-select`) | `Version: 0.8.39+commit.ce47f2c8.Linux.g++` (`solc-select 1.2.0`) | `pipx install solc-select && solc-select install 0.8.39 && solc-select use 0.8.39` | Закреплена в `evm/foundry.toml` |
| Slither | `0.11.6` | `pipx install slither-analyzer && pipx inject slither-analyzer solc-select` | Python 3.12.3 |
| Aderyn | `aderyn 0.6.8` | `curl -sSfL https://github.com/Cyfrin/aderyn/releases/download/aderyn-v0.6.8/source.tar.gz -o source.tar.gz && tar -xzf source.tar.gz && cargo install --path aderyn-0.6.8/aderyn --locked` | Официальные бинарные установщики Cyfrin отозваны в связи с закрытием проекта; собрано из архива исходников релиза `aderyn-v0.6.8` (автоматически использован тулчейн `nightly-2025-09-20`) |
| Rust / Cargo | `rustc 1.99.1 (58cf8f9c3 2026-10-13)` / `cargo 1.99.1 (5f94df478 2026-08-27)` | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh -s -- -y --default-toolchain 1.99.1` | Установлен для сборки Aderyn и последующего этапа 2 |

## Закреплённые зависимости проекта `evm/`

- `OpenZeppelin/openzeppelin-contracts`: тег `v5.7.0` (коммит `cab19933`), субмодуль `evm/lib/openzeppelin-contracts`
- `foundry-rs/forge-std`: тег `v1.17.0` (коммит `f3dae6e`), субмодуль `evm/lib/forge-std`

## Инструменты этапа 2 (Solana / Anchor)

| Инструмент | Версия | Команда установки | Примечание |
| --- | --- | --- | --- |
| Solana CLI (Agave) | `solana-cli 4.1.2 (src:182084b8; feat:c763ae0a, client:Agave)` | `curl -sSfL https://release.anza.xyz/v4.1.2/install \| sh` | Установлен в `~/.local/share/solana/install/active_release/bin` |
| Anchor CLI | `anchor-cli 1.2.2` | `curl -sSfL https://github.com/otter-sec/anchor/releases/download/v1.2.2/anchor-1.2.2-x86_64-unknown-linux-gnu -o ~/.local/bin/anchor && chmod +x ~/.local/bin/anchor` | Репозиторий `otter-sec/anchor`, бинарная сборка |
| Surfpool | `surfpool 1.8.0` | `curl -sSfL https://run.surfpool.run/ \| bash` | Установлен в `~/.local/bin/surfpool` (установщик поставил актуальный релиз 1.8.0) |
| Docker и Docker Compose | `Docker 29.1.3`, `Docker Compose 2.40.3` | `apt-get install -y docker.io docker-compose-v2` | Требуется для запуска Radar |
| Radar | коммит `3439053d8da6339606ec6aee604cf2e1855e43e0` | `curl -sSfL https://raw.githubusercontent.com/auditware/radar/3439053d8da6/install-radar.sh \| bash && git -C ~/.radar checkout 3439053d8da6339606ec6aee604cf2e1855e43e0` | Образ от 2026-09-07, 45 шаблонов |
| mewt | `mewt 4.0.0` | `curl -sSfL https://github.com/trailofbits/mewt/releases/download/v4.0.0/mewt-x86_64-unknown-linux-gnu.tar.xz` -> `~/.local/bin/mewt` | Репозиторий `trailofbits/mewt` |
| Trident | `trident-cli 0.12.0` | `cargo install trident-cli --version 0.12.0 --locked` | Установился, но `trident fuzz run` падает с `BadWorkspace` на Anchor 1.2.2 |

## Закреплённые зависимости каркаса `solana/` (этап 2)

- `anchor-lang`: `1.2.2` (фича `event-cpi`)
- `litesvm`: `0.15.0`
- `proptest`: `1.12.0`
- `solana-message`: `4`, `solana-transaction`: `4`, `solana-signer`: `3`, `solana-keypair`: `3`, `wincode`: `0.5`, `bs58`: `0.5`

## Проверка статуса Aderyn (2026-11-27 11:23:18 UTC / 2026-11-27 14:23:18 MSK)

Выполнено на сервере стенда по запросу автора для фиксации статуса проекта Aderyn.

1. `gh api repos/Cyfrin/aderyn --jq '{archived, pushed_at, updated_at}'`
```json
{"archived":true,"pushed_at":"2026-11-17T12:02:18Z","updated_at":"2026-11-26T00:06:58Z"}
```

2. `curl -sL https://raw.githubusercontent.com/Cyfrin/aderyn/dev/README.md | grep -n -i -A3 retire`
```text
1:## Retirement
2-
3:> **Aderyn is retired and no longer maintained.** There are no supported
4-> installation or upgrade paths. The usage and integration documentation below
5-> is retained for historical reference. Existing installations receive no updates
6-> or support.
--
14:<p align="center"><strong>Retired Solidity static analyzer. Source and documentation retained for reference.
15-</strong></p>
16-<p align="center">
17-    <br />
--
43:**Aderyn was an open-source public good developer tool.** It is a retired Rust-based Solidity smart contract static analyzer designed to help protocol engineers and security researchers find vulnerabilities in Solidity code bases.
44-
45-The [reference documentation](https://aderyn.cyfrin.io/overview) remains available for an in-depth look at Aderyn's historical functionality.
46-
47:The [VS Code extension](https://github.com/Cyfrin/vscode-aderyn/) is also retired
48-and has been delisted from the Visual Studio Marketplace.
49-
50-## Historical features
--
64:Retained shell installer URLs print a retirement notice and exit with an error.
65-Source archives and checksum records remain available for historical reference.
66-
67-Existing installations are not automatically removed. Some package-registry
--
73:The Aderyn Homebrew package is retired. Remove an existing installation with:
74-
75-```sh
76-brew uninstall cyfrin/tap/aderyn
--
81:The Aderyn npm package is retired. Remove an existing global installation with:
82-
83-```sh
84-npm uninstall --global @cyfrin/aderyn
--
104:The [VS Code extension](https://github.com/Cyfrin/vscode-aderyn/) is retired and
105-has been delisted from the Visual Studio Marketplace. Existing users can uninstall
106-Aderyn from VS Code's Extensions view.
107-
--
110:The retired [Aderyn CI Assistant](https://github.com/Cyfrin/aderyn-ci)
111-performed static analysis on Solidity codebases in CI. Its Marketplace listing has
112-been removed, and the integration is no longer maintained. Remove or replace
113-workflow steps referencing `Cyfrin/aderyn-ci`, including tag and commit-SHA pins;
```

3. `curl -sI https://registry.npmjs.org/@cyfrin/aderyn | head -1`
```text
HTTP/2 404 
```

Вывод: репозиторий `Cyfrin/aderyn` подтверждает закрытие проекта (retired, официальные установщики отозваны). По правилу автора основным и единственным статическим анализатором для Solidity далее остаётся Slither (сборка Aderyn `0.6.8` из архива исходников в PR #12 была выполнена до получения этого указания; её сырой вывод сохранён в `experiments/evm-v1/` и не удаляется по правилу 5 из `experiments/README.md`).

## Дополнение среды на этапе 3 (Solana, 2026-11-27)

| Инструмент | Версия | Команда установки / проверки | Примечание |
| --- | --- | --- | --- |
| `cargo-llvm-cov` + `llvm-tools-preview` | `0.9.2` | `rustup component add llvm-tools-preview` и релиз `taiki-e/cargo-llvm-cov v0.9.2` в `~/.cargo/bin` | На тестах LiteSVM даёт 0.00% по коду программы, так как исполняется SBF `.so`, а не хостовый код |
| `mollusk-svm` | проверялись `0.17.1` и `0.10.3` | изолированная проверка в `/tmp/mollusk-test` и `tests-mollusk` | `0.17.1` конфликтует по `wincode` (0.6.1 vs 0.5.5) с `anchor-lang 1.2.2`; `0.10.3` не разбирает sBPF v3 ELF от `solana-cli 4.1.2`. Замеры CU перенесены в LiteSVM `0.15.0` |

### 2026-11-27 (подготовка тестовых сетей, `testnet-prep`)

- `solana-verify 0.5.2`: установлен командой `cargo install --locked solana-verify` в `/root/.cargo/bin/solana-verify`.
