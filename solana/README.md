# Реализация реестра на Rust / Anchor (`solana/`)

Реализация спецификации `spec/requirements.md` для сети Solana (Anchor `1.2.2`, Agave `4.1.2`, Rust `1.99.1`).

## Закреплённые версии

- `rustc` / `cargo`: `1.99.1`
- `solana-cli` (Agave): `4.1.2`
- `anchor-cli` / `anchor-lang`: `1.2.2` (`otter-sec/anchor`, фича `event-cpi`, без `init_if_needed`, `overflow-checks = true`)
- `litesvm`: `0.15.0`
- `proptest`: `1.12.0` (256 случаев, до 25 шагов, зерно `0x5370656374726533`)
- `surfpool`: `1.8.0`

## Сборка и проверка

Важно: тесты запускать в стандартном тестовом профиле `cargo test` (без `--release`, так как `[profile.release]` содержит `lto = "fat"` для SBF и на 8 ГБ RAM завершается по OOM).

```bash
cd solana
anchor build
cp target/idl/assessment_registry.json ../interfaces/solana/assessment_registry.json
cargo test --test test_unit_ops --test test_unit_security -- --nocapture
cargo test --test test_proptest -- --nocapture
cargo clippy --all-targets
radar -p "$PWD"
```

## Развёртывание в локальном Surfpool (`--offline`)

```bash
./solana/scripts/deploy-localnet.sh
```

Сценарий запускает `surfpool start --offline --no-tui --no-deploy`, разворачивает программу через `anchor program deploy`, сразу выполняет `initialize` с `registryChainId = 104`, проверяет состояние аккаунта реестра и записывает `deployments/solana-localnet.json` по формату `interfaces/deployment-file.md`.
