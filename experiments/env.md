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
