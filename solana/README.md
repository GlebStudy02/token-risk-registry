# Каркас Solana (`solana/`) - этап 2 (`probe`)

Программа-заглушка `probe` на Anchor `1.2.2` для проверки инструментов этапа 2 (LiteSVM, `proptest`, Radar, Trident, `mewt`, Surfpool).

## Закреплённые версии

- `rustc` / `cargo`: `1.99.1`
- `solana-cli` (Agave): `4.1.2`
- `anchor-cli` / `anchor-lang`: `1.2.2` (`otter-sec/anchor`, фича `event-cpi`)
- `litesvm`: `0.15.0`
- `proptest`: `1.12.0` (256 случаев, до 20 шагов, фиксированное зерно `0x5370656374726532`)
- `surfpool`: `1.8.0`

## Сборка и проверка

```bash
cd solana
anchor build
cargo test --test test_probe
cargo test --test test_proptest
```

Проверка на локальном Surfpool:

```bash
cd solana
surfpool start --no-tui --no-deploy --port 8899 --ws-port 8900 --no-studio &
anchor program deploy --provider.cluster http://127.0.0.1:8899
cargo test --test test_surfpool -- --ignored --nocapture
```
