# Паспорт измерений этапа 5 (`experiments/measurements/`)

- Дата: 2026-11-27 (UTC 12:48-13:10, MSK 15:48-16:10)
- Базовый коммит кода: `d3764f9` (`main` после PR #19)
- Среда: Ubuntu 24.04.5 LTS x86_64, 4 vCPU, 8 ГБ RAM (`stand`)
- Инструменты:
  - `forge 1.10.1` (`7c15a1d`, 2026-11-26), `anvil 1.10.1`, `solc 0.8.39`, `slither 0.11.6`
  - `rustc 1.99.1`, `solana-cli 4.1.2 (Agave)`, `anchor-cli 1.2.2`, `litesvm 0.15.0`, `proptest 1.12.0`, `surfpool 1.8.0`, `radar 3439053` (45 шаблонов)

## 1. Газ EVM: Osaka и Glamsterdam (`evm/foundry.toml`, `[profile.glamsterdam]`)

- Основной профиль `[profile.default]` (`evm_version = "osaka"`, `isolate = true`) не менялся.
- Профиль `[profile.glamsterdam]` задаёт `evm_version = "osaka"` (компиляция `solc 0.8.39`, так как `solc` отклоняет `evm_version = "amsterdam"` без `settings.experimental`) и `hardfork = "amsterdam"` (правила исполнения Foundry/revm). Порог НФ1 для `glamsterdam` не проверяется (`test/AssessmentRegistry.measure.t.sol`).
- Проверка полноты правил `amsterdam` в Foundry 1.10.1 (`test_Measure_OpcodeGasProbe`, `gas/opcode-probe-*-trace.txt`):
  - **EIP-8037 (многомерный учёт газа создания состояния) - реализован**: `Vm.Gas` разделяет `gasTotalUsed` (обычный газ) и `gasStateUsed` (газ создания состояния). Каждая новая ненулевая ячейка `SSTORE 0->nz` стоит **97 920** `gasStateUsed` + сниженный обычный газ (итого `43 929 -> 125 849`, +81 920 нетто за слот); развёртывание байткода также учитывается в `gasStateUsed` (`8 263 530`).
  - **EIP-8038 (переоценка доступа к состоянию) - реализован частично**: холодный `BALANCE` вырос с 2 600 до 3 000 (+400: `2 617 -> 3 017`), холодный `EXTCODESIZE` вырос на +500 (`2 617 -> 3 117`), `SSTORE nz->nz` вырос на +1 100 (`26 830 -> 27 930`); при этом холодный `SLOAD` остался прежним - 2 100 (`2 182` в обоих профилях, повышения `COLD_SLOAD_COST` нет).

| Операция | Osaka (нетто / брутто) | Glamsterdam: обычный (`regular`) | Glamsterdam: состояние (`state`) | Glamsterdam: возврат (`refund`) | Glamsterdam: всего нетто | Сырые файлы |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `deploy` | 1 237 764 / 1 237 764 | 385 088 | 8 263 530 | 0 | 8 648 618 | `gas/osaka-all-ops.txt`, `gas/glamsterdam-all-ops.txt` |
| `publish` 1-я | 100 431 / 100 431 | 64 631 | 293 760 | 0 | 358 391 | то же |
| `publish` 100-я | 83 367 / 83 367 | 64 667 | 195 840 | 0 | 260 507 | то же |
| `publish` 1000-я | 83 379 / 83 379 | 64 679 | 195 840 | 0 | 260 519 | то же |
| `revoke` издателем | 39 723 / 39 723 | 40 923 | 0 | 0 | 40 923 | то же |
| `revoke` администратором | 35 249 / 35 249 | 36 449 | 0 | 0 | 36 449 | то же |
| `addPublisher` | 47 561 / 47 561 | 31 661 | 97 920 | 0 | 129 581 | то же |
| `removePublisher` | 25 639 / 30 439 | 31 639 | 0 | 6 327 | 25 312 | то же |
| `pause` | 47 043 / 47 043 | 31 143 | 97 920 | 0 | 129 063 | то же |
| `unpause` | 25 046 / 29 846 | 31 046 | 0 | 6 209 | 24 837 | то же |
| `transferOwnership` | 47 875 / 47 875 | 31 975 | 97 920 | 0 | 129 895 | то же |
| `acceptOwnership` | 28 332 / 33 132 | 41 532 | 0 | 8 306 | 33 226 | то же |

Для Solana единицы вычислений (CU) сняты на этапе 3 (`experiments/solana-v1/`): `publish` 1-я = 20 584, 100-я = 17 584, 1000-я = 19 084, `register_subject` = 14 532, `revoke` издателем = 17 589, администратором = 11 208 (порог НФ1 <= 60 000 CU выполнен).

## 2. Цена решения Р-2 (вариант в три ячейки)

Подробная таблица, патч (`r2-three-slots.patch`) и сырые выводы - в `r2-three-slots/summary.md`:
- Osaka (`publish` 100-я): `83 367 -> 105 999` (**+22 632 газа**, порог НФ1 100 000 нарушается).
- Glamsterdam (`publish` 100-я): `260 507 -> 371 159` (**+110 652 газа**, в том числе +97 920 газа состояния и +12 732 обычного газа).

## 3. Сценарий реагирования на компрометацию ключа издателя

Реализованы тесты в обеих ветках кода:
- EVM: `evm/test/AssessmentRegistry.incident.t.sol` (`incident-response/evm-unit.txt`) + живой прогон на Anvil (`incident-response/run-evm-anvil.sh`, `incident-response/evm-anvil.txt`).
- Solana: `solana/programs/assessment_registry/tests/test_incident.rs` (`incident-response/solana-litesvm.txt`) + живой прогон на offline Surfpool (`incident-response/solana-surfpool.txt`).

Все постусловия каждого шага проверены (блокировка A на паузе и после снятия паузы, сохранение старых записей с `revokeReason = 3`, публикация B с теми же хешами отчётов `HASH_1..HASH_3`, итоговые счётчики `token1 = 4`, `token2 = 2`).

| Метрика | Ethereum (Anvil, `osaka`) | Solana (Surfpool, offline) |
| --- | ---: | ---: |
| Подложных публикаций A | 3 | 3 |
| Транзакций реагирования (от `pause` до последней повторной публикации B) | 10 | 10 |
| Всего транзакций сценария (инцидент + реагирование) | 13 | 13 |
| Блок / слот `pause` -> блок / слот последней публикации B | блок 6 -> блок 15 | слот 64 -> слот 67 |
| Разница блоков / слотов (`last - pause`) / всего охвачено (включительно) | 9 / 10 блоков | 3 / 4 слота |

## 4. Залог освобождения от ренты Solana (`getMinimumBalanceForRentExemption`)

Дата замера: `2026-11-27T12:57:26Z` (`2026-11-27 15:57:26+0300`), сырые ответы RPC - в `solana-rent/rent-raw.txt`. Значения полностью совпали во всех трёх сетях (локальный Surfpool, публичный `devnet`, публичный `mainnet-beta`, только чтение):

| Аккаунт | Размер, байт | Лампорты | SOL |
| --- | ---: | ---: | ---: |
| `Publisher` | 42 | 863 600 | 0.00086360 |
| `Subject` | 61 | 960 120 | 0.00096012 |
| `Registry` | 82 | 1 066 800 | 0.00106680 |
| `Assessment` | 121 | 1 264 920 | 0.00126492 |

## 5. Время прогона наборов проверок (3 запуска, медиана)

Сырые данные и журналы 1-го запуска - в `timings/timings.json` и `timings/*.run1.log` (предварительная сборка выполнена до начала серии, чтобы мерить именно время прогона; для `clippy` перед каждым прогоном выполнялся `touch src/lib.rs`).

| Набор | Команда | Запуск 1, с | Запуск 2, с | Запуск 3, с | Медиана, с |
| --- | --- | ---: | ---: | ---: | ---: |
| `forge` модульные (44 теста) | `forge test --match-path test/AssessmentRegistry.t.sol` | 1.091 | 0.187 | 0.194 | **0.194** |
| `forge` газовые (12 тестов) | `forge test --match-path test/AssessmentRegistry.gas.t.sol` | 0.459 | 0.418 | 0.559 | **0.459** |
| `forge` инварианты (256x50) | `forge test --match-path test/AssessmentRegistry.invariant.t.sol` | 14.486 | 13.307 | 13.468 | **13.468** |
| `forge` инцидент (1 тест) | `forge test --match-path test/AssessmentRegistry.incident.t.sol` | 0.219 | 0.224 | 0.247 | **0.224** |
| `cargo` модульные (11 тестов LiteSVM) | `cargo test --test test_unit_ops --test test_unit_security --test test_incident` | 27.717 | 28.121 | 28.853 | **28.121** |
| `cargo` инварианты proptest (256x25) | `cargo test --test test_proptest` | 128.366 | 127.354 | 129.140 | **128.366** |
| Slither (5 контрактов, 102 детектора) | `slither .` | 1.387 | 1.157 | 1.097 | **1.157** |
| Radar (1 файл `lib.rs`, 45 шаблонов) | `radar -p .` | 59.917 | 59.416 | 59.181 | **59.416** |
| Clippy (`--all-targets`, пересборка `lib.rs`) | `touch programs/assessment_registry/src/lib.rs && cargo clippy --all-targets` | 39.673 | 1.588 | 1.640 | **1.640** |

## 6. Покрытие кода и черновик разбора срабатываний анализаторов (для этапа 5 PLAN.md)

- Покрытие EVM (`experiments/evm-v1/coverage.txt`): `src/AssessmentRegistry.sol` - 100.00% строк, операторов, ветвей и функций.
- Покрытие Solana (`experiments/solana-v1/llvm-cov.txt`): `cargo llvm-cov 0.9.2` даёт 0.00% по `src/lib.rs`, так как LiteSVM исполняет скомпилированный sBPF-бинарник `.so` без хост-инструментирования.

### Сводка срабатываний анализаторов (ЧЕРНОВИК - требует подтверждения автора)

| Инструмент | Правило / детектор | Место | Уровень / класс | Черновая оценка (ложное или нет) |
| --- | --- | --- | --- | --- |
| Slither `0.11.6` | `missing-zero-check` | `lib/openzeppelin-contracts/.../Ownable2Step.sol#43` | Low / валидация входа | Ложное: в `Ownable2Step` передача `address(0)` штатно отменяет передачу прав (О8). |
| Slither `0.11.6` | `pragma` | `src/AssessmentRegistry.sol#2` и `lib/openzeppelin-contracts/...` | Informational / сборка | Ложное: наш контракт закреплён на `0.8.39`, библиотека OZ использует `^0.8.20`, компиляция идёт единым `solc 0.8.39`. |
| Slither `0.11.6` | `solc-version` | `lib/openzeppelin-contracts/...` (`^0.8.20`) | Informational / сборка | Ложное: предупреждение относится к нижней границе `^0.8.20`, фактический компилятор - `0.8.39`. |
| Slither `0.11.6` | `unindexed-event-address` | `lib/openzeppelin-contracts/.../Pausable.sol#23,28` | Informational / события | Ложное (код OZ): события `Paused`/`Unpaused` из стандартной библиотеки OpenZeppelin v5.7.0. |
| Radar `3439053` | `Missing has_one Constraint` (4 шт.) | `solana/programs/assessment_registry/src/lib.rs:435,466,491,511` | Low / контроль доступа | Ложное: во всех 4 структурах (`Revoke`, `AddPublisher`, `RemovePublisher`, `AdminAction`) проверка `registry.admin` выполнена явно через `constraint` или в теле `revoke`. |
| Radar `3439053` | `Type Cosplay` | `solana/programs/assessment_registry/src/lib.rs:231` | Low / подмена типа | Ложное: используется `Publisher::try_deserialize` (проверяет 8-байтовый дискриминатор Anchor), владелец аккаунта и PDA проверены явно. |
| Clippy `1.99.1` | `clippy::result_large_err` | `solana/programs/assessment_registry/tests/common/mod.rs:129` | Warning / стиль (только тесты) | Не касается ончейн-кода: тестовая обёртка возвращает `litesvm::types::FailedTransactionMetadata`. В `src/lib.rs` - 0 предупреждений. |
