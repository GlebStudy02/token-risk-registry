# Паспорт прогона этапа 7: тестовые сети (`experiments/testnets/`)

- Дата: 2026-11-30 (UTC 16:10-16:58, MSK 19:10-19:58)
- Базовый коммит: `2966c62` (Sepolia), `1ab5876` (доведение Solana devnet)
- Инструменты: `forge 1.10.1`, `cast 1.10.1`, `anvil 1.10.1`, `solc 0.8.39`, `solana-cli 4.1.2 (Agave)`, `anchor-cli 1.2.2`, `solana-verify 0.5.2`
- В основную сеть ничего не отправлялось; ключи и их содержимое не выводились и в репозиторий не попадали.

## 1. Ethereum Sepolia (`eip155:11155111`)

- Публичный RPC: `https://ethereum-sepolia-rpc.publicnode.com`
- Файл развёртывания: `deployments/eip155-11155111.json` (`format = spectre.registry-deployment/1`, `registryChainId = 11155111`, `implementation = null`)
- Адрес контракта `AssessmentRegistry`: `0x48d705963a57f23071403ecbdfb423c7311a720b` ([Etherscan](https://sepolia.etherscan.io/address/0x48d705963a57f23071403ecbdfb423c7311a720b))
- Транзакция развёртывания: `0xf4b941ddf43ab3eb9232f64917c7b7d4d81ab1ebf818c6c37b2286fd8b3d1a95` ([Etherscan](https://sepolia.etherscan.io/tx/0xf4b941ddf43ab3eb9232f64917c7b7d4d81ab1ebf818c6c37b2286fd8b3d1a95)), блок `12244560`
- `abiSha256`: `ffd2cb0d505791b4501f3b3f86c2df08ca4eb8ddd4190d3da48b36bdf5fb6c1c`
- Сверка исходного кода (Sourcify): **`exact_match`** (job `8e39ce71-c7aa-4c50-96f9-3534abb6bf9c`, [Sourcify](https://sourcify.dev/server/verify-ui/jobs/8e39ce71-c7aa-4c50-96f9-3534abb6bf9c), лог `sepolia-sourcify.txt`).
- Проверка живого состояния после развёртывания (`sepolia-state-check.txt`):
  - `owner`: `0x2b4e587c7Ae3cdC5977d5397A83b37f64FeE9d5D` (администратор стенда)
  - `paused`: `false`
  - `pendingOwner`: `0x0000000000000000000000000000000000000000`
  - `codeBytes`: `5337`
- Команды:
  - переводы: `cast send --account sepolia-deployer --value 0.01ether <admin>` и `--value 0.015ether <publisher>`
  - развёртывание: `SEPOLIA_RPC_URL=... ./evm/script/deploy-sepolia.sh --execute`
  - сверка Sourcify: `forge verify-contract 0x48D705963a57F23071403eCbdfB423C7311a720b src/AssessmentRegistry.sol:AssessmentRegistry --chain-id 11155111 --verifier sourcify --constructor-args <encoded admin> --watch`
  - операции: `addPublisher`, 2x `publish` (токен Sepolia USDC `0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238`, индексы `0` и `1`), `revoke` (индекс `0`, причина `1`)

### Транзакции Sepolia (включая переводы и развёртывание)

| Операция | Хеш транзакции | Блок | Газ | Цена газа, wei | Комиссия (wei / ETH) | Время до `finalized`, с |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `transfer_to_admin` | [`0x43e7e456...c74c24`](https://sepolia.etherscan.io/tx/0x43e7e4567737e62d68425d55e6f1e2613c201d80a190d7f8919b408663c74c24) | 12244554 | 204600 | 10 | 2046000 / 0.000000000002046 | 796.5 |
| `transfer_to_publisher` | [`0x3d9f9a80...061623`](https://sepolia.etherscan.io/tx/0x3d9f9a80025aaa2fae13894d762d83648749e20347aefb2bacd35a25cc061623) | 12244559 | 204600 | 10 | 2046000 / 0.000000000002046 | 1116.1 |
| `deploy_registry` | [`0xf4b941dd...3d1a95`](https://sepolia.etherscan.io/tx/0xf4b941ddf43ab3eb9232f64917c7b7d4d81ab1ebf818c6c37b2286fd8b3d1a95) | 12244560 | 8579596 | 10 | 85795960 / 0.00000000008579596 | 1097.9 |
| `add_publisher` | [`0xcadd6b7e...ceef89`](https://sepolia.etherscan.io/tx/0xcadd6b7e4edd58d91d883e80c03ab938735902e19848dcbd1c764b42f0ceef89) | 12244565 | 129581 | 10 | 1295810 / 0.00000000000129581 | 1045.5 |
| `publish_0` | [`0x9338f641...be885a`](https://sepolia.etherscan.io/tx/0x9338f641fb7ad7cd514b32c635ba96cfc0a37243f66a489d7c6b74aa58be885a) | 12244566 | 358439 | 10 | 3584390 / 0.00000000000358439 | 1017.3 |
| `publish_1` | [`0x067de166...0831ee`](https://sepolia.etherscan.io/tx/0x067de166352ae273aa442ac43ca0726edeaf5b6a2a71ecf5a0ddda2bc50831ee) | 12244567 | 260519 | 10 | 2605190 / 0.00000000000260519 | 1005.4 |
| `revoke_0` | [`0x36dd5499...e72586`](https://sepolia.etherscan.io/tx/0x36dd549995babd702edbfca8afa218a1cb8fd372e4df603a522652086ce72586) | 12244568 | 40935 | 10 | 409350 / 0.00000000000040935 | 993.5 |

Пояснение по комиссии и газу Sepolia:
- Цена газа всех транзакций - `10 wei`; комиссия развёртывания составила **`85 795 960 wei`** (`0.085795960 Gwei`, `0.00000000008579596 ETH`).
- Совпадение рабочих операций с этапом 5 (`hardfork = "amsterdam"`, Glamsterdam / EIP-8037): `add_publisher = 129 581` (этап 5: `129 581`, разница 0), `publish_0 = 358 439` (этап 5: `358 391`, +48 газа за ненулевые байты calldata), `publish_1 = 260 519` (этап 5: `260 519`, разница 0), `revoke_0 = 40 935` (этап 5: `40 923`, +12 газа).
- Отдельно по развёртыванию: в живой Sepolia `deploy` потратил **`8 579 596`** газа, что на **`69 022`** газа меньше замера этапа 5 в `forge test` (`8 648 618`). Контрольный прогон `forge create` на локальном `anvil --hardfork amsterdam` дал ровно **`8 579 596`** газа (расхождение с живой Sepolia - `0` газа). Причина расхождения на 69 022 газа - учёт изолированного вызова `new AssessmentRegistry(admin)` в режиме `forge test` (`isolate = true`, внутренний `CREATE` из тестового контракта с учётом `vm.lastFrameGas()`) против настоящей транзакции создания контракта верхнего уровня (`to: null` от EOA), а не отличие правил сети.

### Чтение записи одним `eth_call` через публичный RPC (`sepolia-eth-call-read.txt`)

- Индекс `0` (`getAssessment(11155111, 0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238, 0)`): `reportHash = 0x94ccdd0cfb91f493abfdf69101ea0b285c78eb5fbc5db6c6bba720153db76f24` - **совпал**, `publisher = 0xAD4D35267F4eD1E41fC31079B42445ED2E4a3DeD`, `observedBlock = 12244565`, `methodVersion = 1`, `riskLevel = 2`, `revokeReason = 1`.
- Индекс `1` (`getAssessment(11155111, 0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238, 1)`): `reportHash = 0xcf00c2163c06598ca467366eecb2d4ef88e8ff7b21e16ff08e59eb43b12c6ae3` - **совпал**, `publisher = 0xAD4D35267F4eD1E41fC31079B42445ED2E4a3DeD`, `observedBlock = 12244566`, `methodVersion = 1`, `riskLevel = 3`, `revokeReason = 0`.

## 2. Solana Devnet (`solana:EtWTRABZaYq6iMfeYKouRu166VU2xqa1`)

- Публичный RPC: `https://api.devnet.solana.com` (с паузами >= 1.3 с между запросами, опросом `finalized` раз в 5 с и паузой 30 с до 5 повторов при 429)
- Файл развёртывания: `deployments/solana-EtWTRABZaYq6iMfeYKouRu166VU2xqa1.json` (`format = spectre.registry-deployment/1`, `registryChainId = 103`, `genesisHash = EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG`)
- `programId`: `6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM` ([Solana Explorer](https://explorer.solana.com/address/6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM?cluster=devnet))
- `configPda`: `FJqA9wHLaBpm8Tm3QzfKNvDNmSMoS7UedmZwRVdLUsBD` ([Solana Explorer](https://explorer.solana.com/address/FJqA9wHLaBpm8Tm3QzfKNvDNmSMoS7UedmZwRVdLUsBD?cluster=devnet))
- `eventAuthority`: `8vU5Xz7ixFGeN3hzcRysYzxyXM1wJq6eaW6ZNarzQDw`
- `deployTx`: `3sVag5KUF81Zrx7ZB2RBkVmTTcB9TeqtbeYuhurHo5Qt2i12LqAFm6tBDapZTbKtsfbBDhKyEG5GVgY76QcyLNC3` ([Solana Explorer](https://explorer.solana.com/tx/3sVag5KUF81Zrx7ZB2RBkVmTTcB9TeqtbeYuhurHo5Qt2i12LqAFm6tBDapZTbKtsfbBDhKyEG5GVgY76QcyLNC3?cluster=devnet)), слот `528011974`
- `idlSha256`: `452877690d5d1d79a165977cd2e5b569a8c17df7f149177bbc93bcd0b4170b2c`
- Проверка живого состояния и держателя права обновления (`solana-program-show.txt`, `solana-init.txt`):
  - `Owner`: `BPFLoaderUpgradeab1e11111111111111111111111`
  - `ProgramData`: `HDMcLZaWXokcLndaXAuRbTbjGpYy6gmHRxgmHiLkr3nf`, `Data Length`: `315 192` байта, баланс программы `0.812064875 SOL`
  - Держатель права обновления (`Authority`): `Hx7fXZxf2D6rja7RijwqYYk8e11FmEhZuH5VBFAMgja1` (deployer)
  - Аккаунт `Registry`: `admin = ExjaJU6YWvrwChhYtWdpAZLCWqDGWNhfjuC6JoKuRCdP`, `pending_admin = 11111111111111111111111111111111`, `paused = false`, `chain_id = 103`
- Сверка исходного кода (`solana-verify 0.5.2`):
  - Воспроизводимая Docker-сборка `solana-verify build --library-name assessment_registry` (1 попытка, лог `solana-verify-build.txt`) завершилась ошибкой: официальный образ `solanafoundation/solana-verifiable-build` для Solana 3.0.1 содержит Cargo `1.84.0` (2025-04-07), который не поддерживает `edition2024`, требуемый зависимостью `toml_datetime 1.1.1+spec-1.1.0` (стек Anchor `1.2.2` / Agave `4.1.2`). Повторы не выполнялись.
  - Программа собрана локально `anchor build --no-idl`; сверка хешей байткода `solana-verify get-executable-hash` и `solana-verify get-program-hash` в devnet (`solana-verify-hashes.txt`) дала полное совпадение: `d73eb2f5b1eca6ceffb11d630d5542aa34961441a288b0f5628358abe6a3f552`.
- Команды:
  - переводы: `solana transfer <dest> <amount> --keypair <deployer> --from <deployer> --fee-payer <deployer> --allow-unfunded-recipient --url https://api.devnet.solana.com`
  - развёртывание и инициализация: `anchor program deploy target/deploy/assessment_registry.so --program-name assessment_registry --program-keypair <program.json> --provider.cluster https://api.devnet.solana.com --provider.wallet <deployer.json>` + `cargo test --test test_deploy_localnet -- --ignored` (`REGISTRY_CHAIN_ID=103`, раздельный `SOLANA_PAYER_PATH`)
  - операции и чтение `getAccountInfo`: `cargo test --test test_devnet_smoke -- --ignored --nocapture` (токен WSOL `So11111111111111111111111111111111111111112`, `add_publisher`, `register_subject`, 2x `publish`, `revoke`)

### Транзакции Solana devnet (включая переводы, развёртывание и инициализацию)

| Операция | Подпись | Слот | CU | Комиссия (лампорты / SOL) | Время до `finalized`, с |
| --- | --- | ---: | ---: | ---: | ---: |
| `transfer_to_payer` | [`2MZPtuGTnH...PLHSfs`](https://explorer.solana.com/tx/2MZPtuGTnHF8o7u5n5wC3pGQR4vgWyYMtiBtSaGHeErDUAzpepj5PfDFvuWoNtAddFidp3grb3saUcH1a4PLHSfs?cluster=devnet) | 528003836 | 150 | 5000 / 0.000005000 | 1.282 |
| `transfer_to_admin` | [`3oJs9fjhnd...teaD6d`](https://explorer.solana.com/tx/3oJs9fjhndgkdK9FyZdN6Rve79oBnq9aMWhtkNM9GbhVkdcswGyjciy7jAEBSo2vrs8BuPcfccKH1mAX4EteaD6d?cluster=devnet) | 528003840 | 150 | 5000 / 0.000005000 | н/д (подтверждена вне таймера) |
| `transfer_to_publisher` | [`3ndcZhrLCk...yfaVMF`](https://explorer.solana.com/tx/3ndcZhrLCkwNBt11v4PgjGiZWjZArrQ5M3nZ6pnsaeChSv1vG5ApiP8De1WWWjWcorN2n74S7CBsqPNZo5yfaVMF?cluster=devnet) | 528010884 | 150 | 5000 / 0.000005000 | 7.461 |
| `deploy_program` | [`3sVag5KUF8...cyLNC3`](https://explorer.solana.com/tx/3sVag5KUF81Zrx7ZB2RBkVmTTcB9TeqtbeYuhurHo5Qt2i12LqAFm6tBDapZTbKtsfbBDhKyEG5GVgY76QcyLNC3?cluster=devnet) | 528011974 | 2670 | 10000 / 0.000010000 | н/д (подтверждена вне таймера) |
| `initialize_registry` | [`34NwVy6Saj...eCbT6V`](https://explorer.solana.com/tx/34NwVy6SajEw2F8MeNCKEGv1dnHkrL99sAfXQxQ4UyyUUcjyMLZfJxdxhVMPhijs9ynhnxnmR9Wi3LD66TeCbT6V?cluster=devnet) | 528012332 | 13441 | 10000 / 0.000010000 | ~12 (полный запуск с компиляцией cargo: 86.782) |
| `add_publisher` | [`2ZWkcr6DWD...pcexzD`](https://explorer.solana.com/tx/2ZWkcr6DWD93WJjNK5Dtwssn5rbxSThQoK1ZjqyjymK7n7CUkjCszGKzNB3pWj6LkgTLzYmu7KKAASoPcTpcexzD?cluster=devnet) | 528012724 | 15035 | 10000 / 0.000010000 | 7.761 |
| `register_subject` | [`4qXibfnxeX...X8i22K`](https://explorer.solana.com/tx/4qXibfnxeXytNYS5ZfMDeoAyfdyUHXpWMEuW8PqJooXQbN5cQepWHEnZfF3qNaPU3tb6A1eQRmVH2waJKdX8i22K?cluster=devnet) | 528012768 | 13032 | 10000 / 0.000010000 | 7.749 |
| `publish_0` | [`2r3ZcTpTeo...AYCZFT`](https://explorer.solana.com/tx/2r3ZcTpTeo51fzotabZ1TbgqUrd2m5N7M3EcNVmJiBj9MPofgWH8SUvhFCb5WUa14n7rqeUuBhSdAVytKdAYCZFT?cluster=devnet) | 528012813 | 19084 | 10000 / 0.000010000 | 7.76 |
| `publish_1` | [`HroaW49SUT...6NKQA8`](https://explorer.solana.com/tx/HroaW49SUTjivVapUKZbZE3Prupq48UXGSqXCE3bxnGzpsrtLfyTpNurK4f33NkpW8UVDPS3mTxQAKBe96NKQA8?cluster=devnet) | 528012857 | 17584 | 10000 / 0.000010000 | 7.748 |
| `revoke_0` | [`5W5WTvkEPS...KuW2hB`](https://explorer.solana.com/tx/5W5WTvkEPShASbrur9eZB2wFmPND6BUcg45DoSbLdrwVe35U8Mr27HVvXw2DMWNK4RUkWakse2ewxnAgBcKuW2hB?cluster=devnet) | 528012901 | 17588 | 5000 / 0.000005000 | 7.736 |

Примечание по CU и финализации в Solana devnet: расход CU в живой сети совпал с замерами этапа 3 в LiteSVM (`publish_0 = 19 084`, `publish_1 = 17 584`, `revoke_0 = 17 588` против `17 589` в LiteSVM, все << порога НФ1 60 000 CU). Время до `finalized` при опросе раз в 5 с - `7.46-7.76 с` (перевод `transfer_to_payer` при шаге 1 с - `1.282 с`).

### Чтение записи одним `getAccountInfo` через публичный RPC (`solana-get-account-read.txt`)

- `Subject` PDA: `HxZf4G3oJxMCrbpHf8CXa6jPw2ogwCbDNc9wdf9tH2xa` (токен `So11111111111111111111111111111111111111112`)
- Индекс `0` (`61gn9tQWNx2yXra2wg5NXRwCrXKW5eQMuMuisrpVXxWL`, 121 Б): `report_hash = 0xa1a1...a1a1` - **совпал**, `publisher = 87bpazhUaVRUeLSEMgBv7q1Ug6EXSRrhZyLiQmcCa7wo`, `observed_slot = 528012768`, `method_version = 1`, `risk_level = 2`, `revoke_reason = 1`.
- Индекс `1` (`Cwin1nAEzfjBVkn3LSmF6hhFez6JK4iBXHpWgtYff7R7`, 121 Б): `report_hash = 0xb2b2...b2b2` - **совпал**, `publisher = 87bpazhUaVRUeLSEMgBv7q1Ug6EXSRrhZyLiQmcCa7wo`, `observed_slot = 528012813`, `method_version = 1`, `risk_level = 3`, `revoke_reason = 0`.

## 3. Воспроизводимая сборка и обновление Solana devnet (`solana-verify`)

- Дата: 2026-11-30 (UTC 17:40-17:48, MSK 20:40-20:48)
- Проверяемый коммит (база эксперимента с дефектами): `391c2aa6c0664ec528b814bcceaa66f6a631e0fe`
- Код программы (`solana/programs/assessment_registry/src/lib.rs`), `Cargo.toml` и `Cargo.lock` не менялись (`git diff 391c2aa..HEAD -- solana/Cargo.toml solana/Cargo.lock solana/programs/assessment_registry/Cargo.toml solana/programs/assessment_registry/src/` пуст).
- Официальный образ сборки (закреплён по digest, свой Dockerfile не потребовался):
  - `solanafoundation/solana-verifiable-build@sha256:2e0b78f44ee76612e9260c7c988570c5e14de6fbd93e0ab07115ec7054473b4f` (тег `4.1.2`)
  - Внутри образа: `rustc 1.95.0 (59807616e 2026-04-14)`, `cargo 1.95.0 (f2d3ce0bd 2026-03-21)`, `cargo-build-sbf 4.1.0`, `platform-tools v1.54`, sBPF `rustc 1.89.0`.
- Инструменты на стенде: `solana-verify 0.5.2`, `solana-cli 4.1.2 (Agave)`, `docker 29.1.3`.
- Выполненные команды:
  1. Воспроизводимая сборка (`solana-verify-build-4.1.2.txt`):
     ```bash
     solana-verify build \
       --base-image solanafoundation/solana-verifiable-build@sha256:2e0b78f44ee76612e9260c7c988570c5e14de6fbd93e0ab07115ec7054473b4f \
       --library-name assessment_registry
     ```
     Размер бинарника `assessment_registry.so`: `341 752` байта; `solana-verify get-executable-hash`: `c4feb372791f72c098b9920c7337e2a4d8ebca8a1c9b11386e9d9ca57c56c092`.
  2. Обновление программы в devnet (`solana-upgrade.txt`):
     ```bash
     solana program deploy solana/target/deploy/assessment_registry.so \
       --program-id 6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM \
       --upgrade-authority <deployer.json> --keypair <deployer.json> \
       --url https://api.devnet.solana.com --output json
     ```
  3. Сверка ончейн-хеша (`solana-verify-reproducible-hashes.txt`, `solana-program-show-post-upgrade.txt`):
     - `solana-verify get-program-hash -u https://api.devnet.solana.com 6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM`: `c4feb372791f72c098b9920c7337e2a4d8ebca8a1c9b11386e9d9ca57c56c092` (**совпал с хешем сборки**).
     - `Last Deployed In Slot`: `528025033`, `Data Length`: `341 752` байта, `Authority`: `Hx7fXZxf2D6rja7RijwqYYk8e11FmEhZuH5VBFAMgja1`, баланс программы: `0.880456875 SOL`.
  4. Локальная сверка из репозитория (`solana-verify-from-repo.txt`, без `--remote` и без отправки PDA в сеть):
     ```bash
     printf 'n\n' | solana-verify verify-from-repo \
       -u https://api.devnet.solana.com \
       --program-id 6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM \
       --commit-hash 391c2aa6c0664ec528b814bcceaa66f6a631e0fe \
       --mount-path solana \
       --library-name assessment_registry \
       --base-image solanafoundation/solana-verifiable-build@sha256:2e0b78f44ee76612e9260c7c988570c5e14de6fbd93e0ab07115ec7054473b4f \
       https://github.com/GlebStudy02/token-risk-registry
     ```
     Итог: `Executable Program Hash from repo: c4feb372791f72c098b9920c7337e2a4d8ebca8a1c9b11386e9d9ca57c56c092`, `On-chain Program Hash: c4feb372791f72c098b9920c7337e2a4d8ebca8a1c9b11386e9d9ca57c56c092`, **`Program hash matches ✅`**.

### Транзакции обновления программы в Solana devnet

| Операция | Подпись | Слот | CU | Комиссия (лампорты / SOL) | Время до `finalized`, с |
| --- | --- | ---: | ---: | ---: | ---: |
| `upgrade_extend_program` | [`4t1kiRA4nV...pm5XNA`](https://explorer.solana.com/tx/4t1kiRA4nVR8s45zrCSpgUB2nshWWw3ke5uX7RRc443rbGKh42Jc4rpud5H5xFpwzMGwKCw9TzdRans1YCpm5XNA?cluster=devnet) | 528025009 | 5040 | 10000 / 0.000010000 | 26.773 (от старта `deploy`) |
| `upgrade_program` | [`o5FQKJJGw9...EQGaiz`](https://explorer.solana.com/tx/o5FQKJJGw9jWhKL1v1BuWH7jaBXrXcjWsLZNageoZQJMJRyotmxWeVu2XePgCAm49xE9jAZPB5YrnwSXVEQGaiz?cluster=devnet) | 528025033 | 2370 | 5000 / 0.000005000 | 29.435 (от старта `deploy`) |

### Проверка сохранности состояния после обновления (`solana-post-upgrade-state.json`)

- `Registry` (`FJqA9wHLaBpm8Tm3QzfKNvDNmSMoS7UedmZwRVdLUsBD`, 82 Б): `admin = ExjaJU6YWvrwChhYtWdpAZLCWqDGWNhfjuC6JoKuRCdP`, `pending_admin = 11111111111111111111111111111111`, `paused = false`, `chain_id = 103`, `bump = 254` - **сохранено**.
- `Assessment #0` (`61gn9tQWNx2yXra2wg5NXRwCrXKW5eQMuMuisrpVXxWL`, 121 Б): `report_hash = 0xa1...a1`, `risk_level = 2`, `revoke_reason = 1` - **сохранено**.
- `Assessment #1` (`Cwin1nAEzfjBVkn3LSmF6hhFez6JK4iBXHpWgtYff7R7`, 121 Б): `report_hash = 0xb2...b2`, `risk_level = 3`, `revoke_reason = 0` - **сохранено**.
