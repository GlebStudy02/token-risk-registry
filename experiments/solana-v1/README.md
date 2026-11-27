# Паспорт прогонов этапа 3 (Anchor / Solana, solana-v1)

- Дата: 2026-11-27
- Коммит проверяемого кода: `ad3052ced0240e824aabe9658ad703c4f2bd4117`
- Программа: `assessment_registry` (`6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM`)
- `idlSha256` (`interfaces/solana/assessment_registry.json`): `452877690d5d1d79a165977cd2e5b569a8c17df7f149177bbc93bcd0b4170b2c`
- Зерно `proptest`: `0x5370656374726533` (ChaCha, 256 случаев, 1..=25 шагов, инварианты I1-I10)
- Инструменты:
  - `rustc 1.99.1 (58cf8f9c3 2026-10-13)`
  - `solana-cli 4.1.2 (src:182084b8; feat:c763ae0a, client:Agave)`
  - `anchor-cli 1.2.2` (`otter-sec/anchor`)
  - `litesvm 0.15.0`, `proptest 1.12.0`
  - `radar` коммит `3439053d8da6` (образ 2026-09-07, 45 шаблонов)
  - `cargo-llvm-cov 0.9.2`
  - `surfpool 1.8.0` (`--offline --no-tui --no-deploy`)

## Сохранённые прогоны

| Файл | Команда запуска | Итог |
| --- | --- | --- |
| `litesvm-unit.txt` | `cd solana && cargo test --test test_unit_ops --test test_unit_security -- --nocapture` | 10/10 тестов пройдено (О1-О9, размеры 61/121 Б, Б13 подмены, заранее пополненные PDA, НФ1 CU) |
| `proptest-invariants.txt` | `cd solana && cargo test --test test_proptest -- --nocapture` | 1/1 пройден: инварианты I1-I10 на 256 случаях (до 25 шагов, 127.64 с) |
| `mollusk.txt` | попытки `mollusk-svm 0.17.1` и `0.10.3` | Не работает с Anchor 1.2.2 + Agave 4.1.2 (`0.17.1` - конфликт `wincode 0.6.1/0.5.5`; `0.10.3` - `solana-sbpf 0.13` не читает sBPF v3 ELF); CU измерены в LiteSVM 0.15.0 |
| `clippy.txt` | `cd solana && cargo clippy --all-targets` | 0 предупреждений в `src/lib.rs`; 1 предупреждение в тестовой обёртке `tests/common/mod.rs` (`result_large_err`), не подавлялось |
| `radar.txt`, `radar.json` | `radar -p $PWD/solana -o $PWD/experiments/solana-v1/radar.json` | 45 шаблонов: 0 High, 0 Medium, 5 Low (4 `Missing has_one Constraint`, 1 `Type Cosplay`), не подавлялись |
| `llvm-cov.txt` | `cd solana && cargo llvm-cov --test test_unit_ops --test test_unit_security --summary-only` | Запустился, но показал 0.00% по `src/lib.rs`: LiteSVM исполняет sBPF-файл `target/deploy/assessment_registry.so`, а не хостовый инструментированный код |
| `surfpool-deploy.log`, `anchor-program-deploy.txt`, `deploy-init.txt` | `./solana/scripts/deploy-localnet.sh` | Развёртывание в offline Surfpool через `anchor program deploy`, немедленная инициализация (`chain_id = 104`) и проверка состояния прошли; записан `deployments/solana-localnet.json` |

## Измеренные единицы вычислений (LiteSVM 0.15.0, порог НФ1 <= 60 000 CU)

| Инструкция | CU |
| --- | --- |
| `initialize` | 13 441 |
| `add_publisher` | 15 035 |
| `register_subject` | 14 532 |
| `publish` (1-я запись) | 20 584 |
| `publish` (100-я запись) | 17 584 |
| `publish` (1000-я запись) | 19 084 |
| `revoke` (издателем) | 17 589 |
| `revoke` (администратором) | 11 208 |
| `pause` | 5 933 |
| `unpause` | 5 937 |
| `remove_publisher` | 7 926 |
| `transfer_ownership` | 6 473 |
| `accept_ownership` | 6 456 |
