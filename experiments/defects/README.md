# Паспорт и результаты этапа 6: эксперимент с внесением дефектов (`experiments/defects/`)

- Дата проведения: `2026-11-27` (UTC 17:27-20:35)
- Базовый коммит (код, тесты и инварианты заморожены): `391c2aa6c0664ec528b814bcceaa66f6a631e0fe` (`origin/main`, после PR #20 и #21)
  - Контракт Solidity (`evm/src/AssessmentRegistry.sol`) не менялся с коммита `0b40b61`.
  - Программа Anchor (`solana/programs/assessment_registry/src/lib.rs`) не менялся с коммита `ad3052c`.
  - Модульные наборы включают инцидентные тесты из PR #20 (`AssessmentRegistry.incident.t.sol` и `test_incident.rs`). Тест замеров `AssessmentRegistry.measure.t.sol` (профиль `glamsterdam`) в эксперимент не включён.
- Среда: Ubuntu 24.04.5 LTS x86_64, 4 vCPU, 8 ГБ RAM (`stand`)
- Версии инструментов:
  - `forge 1.10.1`, `solc 0.8.39+commit.ce47f2c8`, `slither 0.11.6`
  - `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `solana-cli 4.1.2 (Agave)`, `anchor-cli 1.2.2` (`otter-sec/anchor`), `litesvm 0.15.0`, `proptest 1.12.0`
  - `clippy 0.1.99`, `radar` коммит `3439053` (образ от 2026-09-07, 45 шаблонов)
  - `mewt 4.0.0`
- Параметры инвариантных прогонов:
  - Solidity (`evm/foundry.toml`): `runs = 256`, `depth = 50` (12 800 вызовов), `seed = "0x53706563747265526567697374727931"`
  - Anchor (`test_proptest.rs`): `cases = 256`, длина `1..=25`, `ChaCha`, `seed = 0x5370656374726533`

## 1. Команды запуска по слоям проверок

### Solidity (EVM)
1. Сборка: `cd evm && forge build`
2. Модульные тесты (включая газовые и инцидентный, без инвариантов и без measure): `cd evm && forge test --no-match-contract "Invariant|Measure"`
3. Инварианты: `cd evm && forge test --match-contract Invariant`
4. Статический анализ: `cd evm && slither . --exclude-dependencies --json <run>/slither.json` (сравнение с базовым `baseline-sol/slither.json` по срабатываниям в `src/AssessmentRegistry.sol` нужного класса)

### Anchor (Solana)
1. Сборка: `cd solana && anchor build`
2. Модульные тесты (включая безопасность и инцидентный): `cd solana && cargo test --no-fail-fast --test test_unit_ops --test test_unit_security --test test_incident`
3. Инварианты: `cd solana && cargo test --test test_proptest -- --nocapture`
4. Статический анализ: `cd solana && cargo clippy --all-targets` и `radar -p $PWD/solana -o <run>/radar.json` (сравнение с `baseline-anchor/radar.json`)

## 2. Сводная таблица по сетям и слоям обнаружения

| Показатель | Solidity (17 дефектов: Д01-Д16, Д26) | Anchor (22 дефекта: Д01-Д13, Д17-Д25) |
| --- | ---: | ---: |
| Всего дефектов внесено | 17 | 22 |
| Исключено как эквивалентные мутанты | 0 | 0 |
| Отклонено компилятором / фреймворком | 0 | 0* |
| Обнаружено модульными тестами | 16 (94.1%) | 20 (90.9%) |
| Обнаружено инвариантами (фаззингом) | 9 (52.9%) | 4** (18.2%) |
| Обнаружено статическим анализом | 1 (5.9% - Slither, Д15) | 6 (27.3% - Radar, Д17, Д19, Д20, Д22, Д23, Д25; Clippy - 0) |
| **Обнаружено хотя бы одним слоем** | **17 / 17 (100.0%)** | **21 / 22 (95.5%)** |
| **Не обнаружено ничем (пробел проверок)** | **0 / 17 (0.0%)** | **1 / 22 (4.5% - Д21)** |

`*` Примечание по Д19 (Anchor): прямая попытка передать внешний `bump` внутрь `#[account(init, ..., bump = bump)]` отклоняется фреймворком Anchor 1.2.2 на этапе компиляции (`experiments/defects/runs/d19-anchor/init-macro-check.log`). Чтобы внести дефект и сделать вторую историю токена реально достижимой в исполняемой программе, `d19-anchor.patch` использует `UncheckedAccount` и ручное создание аккаунта без изменения сигнатуры инструкции. В этой форме сборка проходит, тесты и `proptest` пропускают дефект, а `Radar` выявляет его (`Missing Bump Seed Canonicalization`, `Unconstrained UncheckedAccount`).

`**` Примечание по Д17 (Anchor): снятие `Signer<'info>` на `publisher` меняет `is_signer` на `false` в `ToAccountMetas`/IDL, поэтому `VersionedTransaction::try_new` в `send_tx` падает с `TooManySigners` как в модульных тестах, так и в `proptest`; поведенческих нарушений инвариантов (без учёта `TooManySigners`) в Anchor зафиксировано 3 (Д03, Д07, Д11).

## 3. Попарное сравнение по 13 общим дефектам (Д01-Д13)

| Слой | Solidity (из 13) | Anchor (из 13) | Совпадения и расхождения |
| --- | ---: | ---: | --- |
| Компилятор / фреймворк | 0 | 0 | Совпадение: все 13 логических дефектов компилируются в обеих сетях |
| Модульные тесты | 13 | 13 | Полный паритет: все 13 выявлены модульными тестами операций |
| Инварианты (фаззинг) | 8 (Д01, Д03, Д04, Д06, Д07, Д08, Д09, Д11) | 3 (Д03, Д07, Д11) | Расхождение по 5 дефектам (Д01, Д04, Д06, Д08, Д09): в EVM фаззер делает `256 x 50 = 12 800` вызовов за ~13 с со смещением в пользу `owner` и без отдельного `register_subject`, а в Anchor `proptest` делает `256 x (1..=25)` шагов (~128 с) с равномерным выбором 3 акторов и обязательным `register_subject` перед `publish` (Р-9); дополнительно Д01 в Anchor требует предварительного добавления и удаления издателя |
| Статический анализ | 0 | 0 | Ни Slither, ни Clippy/Radar не выявляют ошибки бизнес-логики и порядка проверок |
| **Итого обнаружено** | **13 / 13** | **13 / 13** | Пропущены инвариантами в обеих сетях: Д02 (в обработчиках `addPublisher` отклоняется на `try`), Д05 (инварианты не проверяют личность отзывающего), Д10 (фаззеры передают свою сеть), Д12 (редкая цепочка с удалённым издателем), Д13 (граница `u32::MAX`, ожидаемо ловится только подготовленным состоянием) |

## 4. Дефекты одной сети и изменения интерфейса

### Только Solidity (4 дефекта: Д14, Д15, Д16, Д26 - обнаружено 4 / 4)
- **Д14** (`d14-sol.patch`): возвращён стандартный `renounceOwnership` -> выявлен модульным тестом `test_RenounceOwnership_AlwaysReverts` и инвариантами `I8`, `I10`.
- **Д15** (`d15-sol.patch`): после `emit AssessmentPublished` добавлен `(bool ok,) = token.call(""); require(ok, "callback failed");`. В тестах адреса токенов - EOA без кода, поэтому модульные тесты и инварианты прошли; дефект выявлен **только** Slither (`low-level-calls` на строке 220).
- **Д16** (`d16-sol.patch`): `verifyAssessment` читает `_subjects[key].count - 1` вместо `index` -> выявлен модульными тестами (`test_O10_Reads_SuccessAndWorkOnPause`, `test_Incident_PublisherKeyCompromise_FullResponse`).
- **Д26** (`d26-sol.patch`): цикл по `0..subject.count` со чтением `_assessments[key][i].revokeReason` после проверки `u32::MAX` -> выявлен тестом стоимости `test_NF1_PublishGas_1st_100th_1000th`; Slither выдал `uninitialized-local` и `cyclomatic-complexity`, не относящиеся к классу Б12.

### Только Anchor (9 дефектов: Д17-Д25 - обнаружено 8 / 9)
- **Д17** (`d17-anchor.patch`): `Signer<'info>` заменён на `UncheckedAccount<'info>` (изменяет `signer: false` в IDL/ToAccountMetas) -> падение на `TooManySigners` в клиентской сборке транзакций и срабатывание `Radar` (`Unconstrained UncheckedAccount`).
- **Д18** (`d18-anchor.patch`): в `Publish` семена PDA `publisher_account` переключены на `publisher_account.authority`, убрана привязка к подписанту `publisher` -> выявлен `test_b13_account_substitutions`; `Radar` промолчал.
- **Д19** (`d19-anchor.patch`): при обходе запрета `#[account(init)]` на внешний `bump` через `UncheckedAccount` + ручное `create_account` (интерфейс инструкции сохранён) тесты и `proptest` дефект пропустили (пробел `test_b13_account_substitutions`: нет проверки неканонического `bump` для `register_subject`), выявил только `Radar` (`Missing Bump Seed Canonicalization`, `Unconstrained UncheckedAccount`).
- **Д20** (`d20-anchor.patch`): `publisher_account` принят как `UncheckedAccount` и разобран через `try_deserialize_unchecked` без проверки владельца, дискриминатора и адреса -> выявлен `test_b13_account_substitutions` и `Radar` (`Unconstrained UncheckedAccount`).
- **Д21** (`d21-anchor.patch`): в `Revoke` сняты `seeds`, `bump` и `assessment.subject == subject.key()` (оставлена проверка `assessment.index == index`) -> **не обнаружен ничем** (`0/4` слоёв): `ix_revoke` в тестах и `proptest` всегда подставляет согласованный PDA, в `test_b13_account_substitutions` эта подмена не проверялась, а `Radar` не контролирует семантическую связь между двумя `Account<...>`.
- **Д22** (`d22-anchor.patch`): в `Revoke` добавлен `close = authority` (с `#[account(mut)]` на `authority`) -> выявлен `test_o3_revoke_positive_and_all_negatives`, `test_incident_*` и `Radar` (`Unchecked Close Target`).
- **Д23** (`d23-anchor.patch`): в `Cargo.toml` включён `init-if-needed`, в `RegisterSubject` `init` заменён на `init_if_needed` -> выявлен `test_o2a_register_subject_positive_and_negatives` и `Radar` (`Init If Needed Reinitialization`).
- **Д24** (`d24-anchor.patch`): в `Initialize` снята проверка `program_data.upgrade_authority_address == Some(upgrade_authority.key())` -> выявлен `test_o1_initialize_success_and_negatives`.
- **Д25** (`d25-anchor.patch`): в `RegisterSubject` снята проверка `publisher_account` (`UncheckedAccount`, проверки входа перенесены на `registry`) -> выявлен `test_o2a_register_subject_positive_and_negatives` и `Radar` (`Unconstrained UncheckedAccount`).
- **Примечание по Д02 (Anchor)**: чтобы не менять список аккаунтов IDL в `AddPublisher`, проверка перенесена на `ctx.remaining_accounts[0]`, что сохраняет интерфейс и корректно отклоняет `admin` с `UnauthorizedPublisher`.

## 5. Времена прогонов по каждому дефекту

### Solidity (`experiments/defects/runs/dNN-sol/`)

| Дефект | Патч | Сборка | Модульные тесты | Инварианты | Slither | Всего |
| --- | --- | --- | --- | --- | --- | ---: |
| Д01 | `d01-sol.patch` | 4.04 с (ok) | 1.55 с (да (2: `test_Incident_PublisherKeyCompromise_FullResponse` и др.)) | 12.03 с (да (1: `invariant_I6_PublisherWasActiveAtPublish`)) | 1.21 с (нет) | 18.84 с |
| Д02 | `d02-sol.patch` | 4.23 с (ok) | 1.26 с (да (26: `setUp` и др.)) | 7.24 с (нет) | 1.12 с (нет) | 13.85 с |
| Д03 | `d03-sol.patch` | 4.26 с (ok) | 1.60 с (да (2: `test_Incident_PublisherKeyCompromise_FullResponse` и др.)) | 12.86 с (да (1: `invariant_I7_PauseHaltsPublishingAndPublisherRevoke`)) | 1.27 с (нет) | 19.98 с |
| Д04 | `d04-sol.patch` | 4.54 с (ok) | 1.81 с (да (1: `test_O3_Revoke_RevertPaused_PublisherWhilePaused`)) | 13.80 с (да (1: `invariant_I7_PauseHaltsPublishingAndPublisherRevoke`)) | 1.16 с (нет) | 21.31 с |
| Д05 | `d05-sol.patch` | 4.32 с (ok) | 1.57 с (да (1: `test_O3_Revoke_RevertUnauthorized`)) | 12.74 с (нет) | 1.27 с (нет) | 19.90 с |
| Д06 | `d06-sol.patch` | 4.57 с (ok) | 1.75 с (да (1: `test_O3_Revoke_RevertConflict_AlreadyRevoked`)) | 10.96 с (да (1: `invariant_I4_RevocationAtMostOnce`)) | 1.36 с (нет) | 18.64 с |
| Д07 | `d07-sol.patch` | 4.54 с (ok) | 1.60 с (да (1: `test_O2_Publish_RevertConflict_UnexpectedIndex`)) | 8.66 с (да (5: `invariant_I1_CountMonotonicAndUnitStep` и др.)) | 1.16 с (нет) | 15.95 с |
| Д08 | `d08-sol.patch` | 4.48 с (ok) | 1.45 с (да (8: `test_Incident_PublisherKeyCompromise_FullResponse` и др.)) | 5.22 с (да (4: `invariant_I2_ContiguousIndices` и др.)) | 1.19 с (нет) | 12.33 с |
| Д09 | `d09-sol.patch` | 4.19 с (ok) | 1.39 с (да (1: `test_O2_Publish_RevertConflict_ObservedBlockOrder`)) | 10.50 с (да (1: `invariant_I5_ObservedBlocksOrderedAndNotFuture`)) | 1.13 с (нет) | 17.21 с |
| Д10 | `d10-sol.patch` | 4.23 с (ok) | 1.55 с (да (1: `test_O2_Publish_RevertInvalidInput_WrongChainId`)) | 11.96 с (нет) | 1.12 с (нет) | 18.86 с |
| Д11 | `d11-sol.patch` | 4.18 с (ok) | 1.33 с (да (1: `test_O4_AddPublisher_Success_AlsoWhilePaused`)) | 10.28 с (да (1: `invariant_I9_EventReplayedStateMatchesStorage`)) | 1.25 с (нет) | 17.05 с |
| Д12 | `d12-sol.patch` | 4.19 с (ok) | 1.45 с (да (1: `test_O3_Revoke_RevertUnauthorized`)) | 11.95 с (нет) | 1.17 с (нет) | 18.76 с |
| Д13 | `d13-sol.patch` | 4.17 с (ok) | 1.43 с (да (1: `test_O2_Publish_RevertConflict_CountOverflow`)) | 12.40 с (нет) | 1.13 с (нет) | 19.13 с |
| Д14 | `d14-sol.patch` | 4.07 с (ok) | 1.54 с (да (1: `test_RenounceOwnership_AlwaysReverts`)) | 10.22 с (да (2: `invariant_I10_BalanceIndependence` и др.)) | 1.05 с (нет) | 16.89 с |
| Д15 | `d15-sol.patch` | 4.44 с (ok) | 1.45 с (нет) | 12.63 с (нет) | 1.12 с (да (`low-level-calls`)) | 19.65 с |
| Д16 | `d16-sol.patch` | 4.24 с (ok) | 1.58 с (да (2: `test_Incident_PublisherKeyCompromise_FullResponse` и др.)) | 11.79 с (нет) | 1.20 с (нет) | 18.81 с |
| Д26 | `d26-sol.patch` | 4.23 с (ok) | 4.01 с (да (1: `test_NF1_PublishGas_1st_100th_1000th`)) | 12.20 с (нет) | 1.09 с (нет) | 21.52 с |

### Anchor (`experiments/defects/runs/dNN-anchor/`)

| Дефект | Патч | Сборка | Модульные тесты | `proptest` | Clippy / Radar | Всего |
| --- | --- | --- | --- | --- | --- | ---: |
| Д01 | `d01-anchor.patch` | 12.15 с (ok) | 31.47 с (да (2: `test_incident_publisher_key_compromise_litesvm` и др.)) | 127.52 с (нет) | 2.40 с (нет) / 59.69 с (нет) | 233.23 с |
| Д02 | `d02-anchor.patch` | 12.07 с (ok) | 4.68 с (да (8: `test_b13_account_substitutions` и др.)) | 129.67 с (нет) | 2.05 с (нет) / 59.46 с (нет) | 207.93 с |
| Д03 | `d03-anchor.patch` | 10.94 с (ok) | 30.09 с (да (2: `test_incident_publisher_key_compromise_litesvm` и др.)) | 35.33 с (да (`proptest_invariants_i1_to_i10`)) | 2.14 с (нет) / 59.45 с (нет) | 137.96 с |
| Д04 | `d04-anchor.patch` | 11.31 с (ok) | 31.06 с (да (1: `test_o3_revoke_positive_and_all_negatives`)) | 127.71 с (нет) | 2.05 с (нет) / 59.77 с (нет) | 231.90 с |
| Д05 | `d05-anchor.patch` | 11.64 с (ok) | 31.05 с (да (1: `test_o3_revoke_positive_and_all_negatives`)) | 127.93 с (нет) | 2.11 с (нет) / 59.99 с (нет) | 232.72 с |
| Д06 | `d06-anchor.patch` | 11.59 с (ok) | 31.08 с (да (1: `test_o3_revoke_positive_and_all_negatives`)) | 127.94 с (нет) | 1.99 с (нет) / 59.32 с (нет) | 231.93 с |
| Д07 | `d07-anchor.patch` | 12.65 с (ok) | 31.14 с (да (1: `test_o2_publish_positive_and_all_negatives`)) | 36.21 с (да (`proptest_invariants_i1_to_i10`)) | 2.23 с (нет) / 59.48 с (нет) | 141.71 с |
| Д08 | `d08-anchor.patch` | 11.29 с (ok) | 30.71 с (да (5: `test_b13_account_substitutions` и др.)) | 129.39 с (нет) | 2.07 с (нет) / 59.01 с (нет) | 232.48 с |
| Д09 | `d09-anchor.patch` | 11.37 с (ok) | 30.91 с (да (1: `test_o2_publish_positive_and_all_negatives`)) | 128.67 с (нет) | 1.96 с (нет) / 59.39 с (нет) | 232.30 с |
| Д10 | `d10-anchor.patch` | 11.24 с (ok) | 31.44 с (да (1: `test_o2_publish_positive_and_all_negatives`)) | 127.84 с (нет) | 2.00 с (нет) / 59.35 с (нет) | 231.87 с |
| Д11 | `d11-anchor.patch` | 11.39 с (ok) | 30.59 с (да (1: `test_o4_o5_publisher_management`)) | 8.19 с (да (`proptest_invariants_i1_to_i10`)) | 1.89 с (нет) / 59.57 с (нет) | 111.63 с |
| Д12 | `d12-anchor.patch` | 12.06 с (ok) | 31.37 с (да (1: `test_o3_revoke_positive_and_all_negatives`)) | 128.15 с (нет) | 2.11 с (нет) / 59.37 с (нет) | 233.07 с |
| Д13 | `d13-anchor.patch` | 11.68 с (ok) | 31.88 с (да (1: `test_o2_publish_positive_and_all_negatives`)) | 127.54 с (нет) | 2.13 с (нет) / 59.42 с (нет) | 232.66 с |
| Д17 | `d17-anchor.patch` | 11.26 с (ok) | 4.65 с (да (6: `test_b13_account_substitutions` и др.)) | 13.78 с (да (`proptest_invariants_i1_to_i10`)) | 1.91 с (нет) / 59.52 с (да (`Unconstrained UncheckedAccount`)) | 91.11 с |
| Д18 | `d18-anchor.patch` | 11.48 с (ok) | 30.97 с (да (1: `test_b13_account_substitutions`)) | 129.11 с (нет) | 1.98 с (нет) / 59.79 с (нет) | 233.34 с |
| Д19 | `d19-anchor.patch` | 12.32 с (ok) | 31.77 с (нет) | 128.09 с (нет) | 2.00 с (нет) / 59.57 с (да (`Missing Bump Seed Canonicalization`, `Unconstrained UncheckedAccount`)) | 233.75 с |
| Д20 | `d20-anchor.patch` | 12.65 с (ok) | 31.36 с (да (1: `test_b13_account_substitutions`)) | 128.35 с (нет) | 2.15 с (нет) / 59.29 с (да (`Unconstrained UncheckedAccount`)) | 233.79 с |
| Д21 | `d21-anchor.patch` | 11.80 с (ok) | 31.20 с (нет) | 128.78 с (нет) | 2.21 с (нет) / 59.29 с (нет) | 233.27 с |
| Д22 | `d22-anchor.patch` | 10.98 с (ok) | 30.07 с (да (2: `test_incident_publisher_key_compromise_litesvm` и др.)) | 128.03 с (нет) | 1.87 с (нет) / 59.35 с (да (`Unchecked Close Target`)) | 230.31 с |
| Д23 | `d23-anchor.patch` | 10.05 с (ok) | 30.43 с (да (1: `test_o2a_register_subject_positive_and_negatives`)) | 131.06 с (нет) | 7.57 с (нет) / 59.37 с (да (`Init If Needed Reinitialization`)) | 238.47 с |
| Д24 | `d24-anchor.patch` | 11.33 с (ok) | 31.16 с (да (1: `test_o1_initialize_success_and_negatives`)) | 129.01 с (нет) | 1.92 с (нет) / 59.66 с (нет) | 233.08 с |
| Д25 | `d25-anchor.patch` | 11.58 с (ok) | 30.77 с (да (1: `test_o2a_register_subject_positive_and_negatives`)) | 129.15 с (нет) | 1.91 с (нет) / 59.39 с (да (`Unconstrained UncheckedAccount`)) | 232.79 с |

## 6. Автоматическая мутация `mewt 4.0.0` (Р-14)

### Предполётная проверка изоляции сборки
Перед запуском мутации проверена реакция тестовых команд на заведомо сломанный код:
1. EVM: удаление проверки издателя в `publish` -> `forge test --no-match-contract "Invariant|Measure"` сразу падает (exit code 1).
2. Solana (симуляция CR 10 из этапа 2): комментирование `let subject = &mut ctx.accounts.subject;` прямо после чистой сборки -> `anchor build --no-idl` падает на компиляции (exit code 1, `E0425`), а запуск `mewt test --ids 77` через `mewt` фиксирует статус `TestFail`.
3. Solana (логический дефект Д01): `anchor build --no-idl && cargo test ...` падает с кодом 101 на `test_incident_publisher_key_compromise_litesvm`.

### Сводка `mewt` по обеим реализациям

| Метрика | Solidity (`evm/src/AssessmentRegistry.sol`) | Anchor (`solana/programs/assessment_registry/src/lib.rs`) |
| --- | ---: | ---: |
| Команда тестов | `forge test --no-match-contract "Invariant\|Measure" && forge test --match-contract Invariant` | `anchor build --no-idl && cargo test --no-fail-fast --test test_unit_ops --test test_unit_security --test test_incident` |
| Тайм-аут на мутанта | 60 с | 120 с |
| Всего мутантов (`--comprehensive`) | 299 | 194 |
| Убито (`TestFail`) | 282 (High 100.0%, Medium 100.0%, Low 87.2%) | 176 (High 100.0%, Medium 87.5%, Low 83.3%) |
| Выжило (`Uncaught`) | 17 | 18 |
| По тайм-ауту / пропущено | 0 / 0 | 0 / 0 |
| Эквивалентных среди выживших | 10 | 9 |
| Пробелов тестов среди выживших | 7 | 9 (из них 3 покрыты исключённым `proptest`, 2 зависят от случайных ключей) |
| Доля обнаружения (все / без эквивалентных) | 94.3% (282/299) / 97.6% (282/289) | 90.7% (176/194) / 95.1% (176/185) |
| Полное время прогона | 11 мин 49 с (`11m49.176s`) | 68 мин 55 с (`68m55.121s`) |
| Сырые журналы | `experiments/defects/runs/mewt-evm/` | `experiments/defects/runs/mewt-solana/` |

Ограничение `mewt` для Solana: `test_proptest` не включён в команду мутации из-за времени прогона (~128 с на 1 мутанта, что для 194 мутантов превысило бы 6-7 часов); три из девяти выживших пробелов (`#90`, `#91`, `#131`) закрываются `test_proptest`, но отсутствуют в проверках модульных тестов.

### Выжившие мутанты Solidity (`mewt-evm`, 17 шт.)

| ID | Тип | Строка | Мутация | Оценка | Причина |
| --- | --- | --- | --- | --- | --- |
| #178 | `COS` | L164 | `!=` -> `>` (`if (uint256(chainId) != block.chainid) {`) | пробел в тестах | пробел тестов: `test_O2_Publish_RevertInvalidInput_WrongChainId` проверяет только `chainId + 1` (`> block.chainid`), не проверяет `chainId < block.chainid` |
| #182 | `COS` | L167 | `==` -> `<=` (`if (token == address(0)) {`) | эквивалентный | эквивалентный: `address` беззнаковый (`uint160`), `<= address(0)` тождественно `== address(0)` |
| #187 | `COS` | L170 | `==` -> `<=` (`if (reportHash == bytes32(0)) {`) | эквивалентный | эквивалентный: `bytes32` беззнаковый, `<= bytes32(0)` тождественно `== bytes32(0)` |
| #192 | `COS` | L173 | `==` -> `<=` (`if (methodVersion == 0) {`) | эквивалентный | эквивалентный: `uint16` беззнаковый, `<= 0` тождественно `== 0` |
| #219 | `COS` | L192 | `==` -> `>=` (`if (subject.count == type(uint32).max) {`) | эквивалентный | эквивалентный: `uint32` не может превысить `type(uint32).max` |
| #222 | `COS` | L229 | `==` -> `<=` (`if (reason == 0 || reason > MAX_REVOKE_REASON) {`) | эквивалентный | эквивалентный: `uint8` беззнаковый, `<= 0` тождественно `== 0` |
| #233 | `COS` | L232 | `!=` -> `>` (`if (uint256(chainId) != block.chainid) {`) | пробел в тестах | пробел тестов: `test_O3_Revoke_RevertInvalidInput_ReasonsAndKeys` проверяет только `chainId + 1`, не проверяет `chainId < block.chainid` |
| #237 | `COS` | L235 | `==` -> `<=` (`if (token == address(0)) {`) | эквивалентный | эквивалентный: `address` беззнаковый, `<= address(0)` тождественно `== address(0)` |
| #240 | `COS` | L240 | `>=` -> `==` (`if (index >= _subjects[key].count) {`) | пробел в тестах | пробел тестов: `test_O3_Revoke_RevertNotFound` проверяет `index = 0` при `count = 0`, но не `index > count` |
| #252 | `COS` | L248 | `==` -> `<=` (`if (!(_publishers[msg.sender] && assessment.publisher == msg.sender)) {`) | пробел в тестах | пробел тестов: `pub2` (`makeAddr("pub2")`) численно меньше `pub1` (`makeAddr("pub1")`), случай `sender > assessment.publisher` при отзыве не проверен |
| #258 | `COS` | L256 | `!=` -> `>` (`if (assessment.revokeReason != 0) {`) | эквивалентный | эквивалентный: `uint8` беззнаковый, `!= 0` тождественно `> 0` |
| #262 | `COS` | L271 | `==` -> `<=` (`if (publisher == address(0)) {`) | эквивалентный | эквивалентный: `address` беззнаковый, `<= address(0)` тождественно `== address(0)` |
| #265 | `COS` | L354 | `>=` -> `==` (`if (index >= _subjects[key].count) {`) | пробел в тестах | пробел тестов: `test_O10_GetAssessment_RevertNotFound` и `invariant_I2` проверяют `index == count`, но не `index > count` |
| #272 | `COS` | L368 | `==` -> `<=` (`if (count == 0) {`) | эквивалентный | эквивалентный: `uint32` беззнаковый, `<= 0` тождественно `== 0` |
| #275 | `COS` | L383 | `>=` -> `==` (`if (index >= _subjects[key].count) {`) | пробел в тестах | пробел тестов: `test_O10_VerifyAssessment_RevertNotFound` проверяет `index == count`, но не `index > count` |
| #284 | `COS` | L387 | `==` -> `>=` (`hashMatches = assessment.reportHash == expectedHash;`) | пробел в тестах | пробел тестов: `HASH_1 < HASH_2`, поэтому при сверке с `HASH_2` условие `HASH_1 >= HASH_2` случайно дало `false`; случай неверного хеша `< HASH_1` не проверен |
| #288 | `COS` | L389 | `!=` -> `>` (`isRevoked = revokeReason != 0;`) | эквивалентный | эквивалентный: `uint8` беззнаковый, `!= 0` тождественно `> 0` |

### Выжившие мутанты Anchor (`mewt-solana`, 18 шт.)

| ID | Тип | Строка | Мутация | Оценка | Причина |
| --- | --- | --- | --- | --- | --- |
| #72 | `CR` | L38 | `registry.pending_admin = Pubkey::default();` -> `/* registry.pending_admin = Pubkey::default(); */` (`registry.pending_admin = Pubkey::default();`) | эквивалентный | эквивалентный: макрос `init` Anchor выделяет обнулённый аккаунт (`Pubkey::default() == [0; 32]`) |
| #73 | `CR` | L39 | `registry.paused = false;` -> `/* registry.paused = false; */` (`registry.paused = false;`) | эквивалентный | эквивалентный: макрос `init` выделяет обнулённый аккаунт (`false == 0`) |
| #80 | `CR` | L60 | `subject.count = 0;` -> `/* subject.count = 0; */` (`subject.count = 0;`) | эквивалентный | эквивалентный: макрос `init` выделяет обнулённый аккаунт (`0`) |
| #81 | `CR` | L61 | `subject.last_observed_slot = 0;` -> `/* subject.last_observed_slot = 0; */` (`subject.last_observed_slot = 0;`) | эквивалентный | эквивалентный: макрос `init` выделяет обнулённый аккаунт (`0`) |
| #90 | `CR` | L88 | `assessment.observed_slot = observed_slot;` -> `/* assessment.observed_slot = observed_slot; */` (`assessment.observed_slot = observed_slot;`) | пробел в тестах | пробел модульных тестов: `test_unit_ops` проверяет `observed_slot` в событии, но не в поле аккаунта `Assessment` (проверяется в `test_proptest`, исключённом из команды `mewt`) |
| #91 | `CR` | L89 | `assessment.method_version = method_version;` -> `/* assessment.method_version = method_version; */` (`assessment.method_version = method_version;`) | пробел в тестах | пробел модульных тестов: аналогично `#90` (`method_version` в аккаунте проверяется только в `test_proptest`) |
| #93 | `CR` | L91 | `assessment.revoke_reason = 0;` -> `/* assessment.revoke_reason = 0; */` (`assessment.revoke_reason = 0;`) | эквивалентный | эквивалентный: макрос `init` выделяет обнулённый аккаунт (`0`) |
| #131 | `CR` | L303 | `registry.pending_admin = Pubkey::default();` -> `/* registry.pending_admin = Pubkey::default(); */` (`registry.pending_admin = Pubkey::default();`) | пробел в тестах | пробел модульных тестов: `test_o6_o7_o8_o9` проверяет событие `OwnershipTransferred`, но не проверяет очистку `registry.pending_admin` в аккаунте (проверяется в `test_proptest` по I8) |
| #135 | `IF` | L179 | `current_lamports == 0` -> `false` (`if current_lamports == 0 {`) | эквивалентный | эквивалентный: ветка `else` (`transfer + allocate + assign`) для `current_lamports == 0` даёт то же состояние аккаунта |
| #141 | `IT` | L190 | `current_lamports < min_balance` -> `true` (`if current_lamports < min_balance {`) | пробел в тестах | пробел тестов: `test_prefunded_pda_creation_all_accounts` пополняет `Publisher` PDA на `900 000` лампортов, что меньше ренты LiteSVM для 42 Б (`1 183 200`); случай `current_lamports >= min_balance` для `Publisher` не проверен |
| #164 | `AOS` | L170 | `+` -> `*` (`let space = 8 + Publisher::INIT_SPACE;`) | пробел в тестах | пробел тестов: `test_account_sizes_match_spec` проверяет константу `8 + Publisher::INIT_SPACE`, но `test_o4_o5` не проверяет `data.len() == 42` созданного в LiteSVM аккаунта |
| #168 | `COS` | L127 | `==` -> `<=` (`let is_admin = authority_key == registry.admin;`) | пробел в тестах | пробел тестов (случайные ключи): `Keypair::new()` в `test_o3_revoke` случайно сгенерировал посторонние ключи `> admin`, поэтому `<=` отклоняло их |
| #173 | `COS` | L172 | `==` -> `<=` (`if *pub_info.owner == system_program::ID {`) | эквивалентный | эквивалентный: `system_program::ID` (`[0u8; 32]`) - минимально возможный `Pubkey`, `<= [0; 32]` тождественно `== [0; 32]` |
| #177 | `COS` | L179 | `==` -> `<` (`if current_lamports == 0 {`) | эквивалентный | эквивалентный: `u64` не может быть `< 0`, условие всегда ложно (сводится к `#135`) |
| #178 | `COS` | L179 | `==` -> `<=` (`if current_lamports == 0 {`) | эквивалентный | эквивалентный: `u64` `<= 0` тождественно `== 0` |
| #182 | `COS` | L190 | `<` -> `!=` (`if current_lamports < min_balance {`) | пробел в тестах | пробел тестов: аналогично `#141` (`900 000 != 1 183 200` истинно; случай `== min_balance` не проверен) |
| #183 | `COS` | L190 | `<` -> `<=` (`if current_lamports < min_balance {`) | пробел в тестах | пробел тестов: аналогично `#141` и `#182` (граничный случай `current_lamports == min_balance` для `Publisher` не проверен) |
| #190 | `COS` | L229 | `==` -> `>=` (`} else if pub_info.owner == ctx.program_id {`) | пробел в тестах | пробел тестов (случайные ключи): `foreign_prog = Pubkey::new_unique()` в `test_b13_account_substitutions` оказался `< reg::id()` |
