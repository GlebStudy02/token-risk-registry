# Паспорт прогона этапа 7: тестовые сети (`experiments/testnets/`)

- Дата: 2026-11-30 (UTC 16:10-16:35, MSK 19:10-19:35)
- Базовый коммит: `2966c62` (`main`)
- Инструменты: `forge 1.10.1`, `cast 1.10.1`, `solc 0.8.39`, `solana-cli 4.1.2 (Agave)`, `anchor-cli 1.2.2`, `solana-verify 0.5.2`
- В основную сеть ничего не отправлялось; ключи и их содержимое не выводились и в репозиторий не добавлялись.

## 1. Ethereum Sepolia (`eip155:11155111`) - выполнено полностью

- Публичный RPC: `https://ethereum-sepolia-rpc.publicnode.com`
- Файл развёртывания: `deployments/eip155-11155111.json` (`format = spectre.registry-deployment/1`, `registryChainId = 11155111`, `implementation = null`)
- Адрес контракта `AssessmentRegistry`: `0x48d705963a57f23071403ecbdfb423c7311a720b` ([Etherscan](https://sepolia.etherscan.io/address/0x48d705963a57f23071403ecbdfb423c7311a720b))
- Транзакция развёртывания: `0xf4b941ddf43ab3eb9232f64917c7b7d4d81ab1ebf818c6c37b2286fd8b3d1a95` ([Etherscan](https://sepolia.etherscan.io/tx/0xf4b941ddf43ab3eb9232f64917c7b7d4d81ab1ebf818c6c37b2286fd8b3d1a95)), блок `12244560`
- `abiSha256`: `ffd2cb0d505791b4501f3b3f86c2df08ca4eb8ddd4190d3da48b36bdf5fb6c1c`
- Сверка исходного кода (Sourcify): **`exact_match`** (job `8e39ce71-c7aa-4c50-96f9-3534abb6bf9c`, [Sourcify job](https://sourcify.dev/server/verify-ui/jobs/8e39ce71-c7aa-4c50-96f9-3534abb6bf9c), лог `sepolia-sourcify.txt`).
- Проверка живого состояния после развёртывания (`sepolia-state-check.txt`):
  - `owner`: `0x2b4e587c7Ae3cdC5977d5397A83b37f64FeE9d5D` (администратор стенда)
  - `paused`: `false`
  - `pendingOwner`: `0x0000000000000000000000000000000000000000`
  - `codeBytes`: `5337`
- Команды:
  - переводы: `cast send --account sepolia-deployer --value 0.01ether <admin>` и `--value 0.015ether <publisher>`
  - развёртывание: `SEPOLIA_RPC_URL=... ./evm/script/deploy-sepolia.sh --execute` (при первом мгновенном вызове `cast call` балансировщик publicnode вернул отстающий узел; проверка состояния и запись `deployments/eip155-11155111.json` выполнены по сохранённому `broadcast/.../11155111/run-latest.json` без повторного развёртывания)
  - сверка Sourcify: `forge verify-contract 0x48D705963a57F23071403eCbdfB423C7311a720b src/AssessmentRegistry.sol:AssessmentRegistry --chain-id 11155111 --verifier sourcify --constructor-args <encoded admin> --watch`
  - операции: `addPublisher`, 2x `publish` (токен Sepolia USDC `0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238`, индексы `0` и `1`), `revoke` (индекс `0`, причина `1`)

### Транзакции Sepolia (включая переводы и развёртывание)

| Операция | Хеш транзакции | Блок | Газ | Цена газа, wei | Комиссия (wei / ETH) | Время до `finalized`, с |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `transfer_to_admin` | [`0x43e7e456...c74c24`](https://sepolia.etherscan.io/tx/0x43e7e4567737e62d68425d55e6f1e2613c201d80a190d7f8919b408663c74c24) | 12244554 | 204600 | 10 | 2046000 / 0.000000000002 | 796.5 |
| `transfer_to_publisher` | [`0x3d9f9a80...061623`](https://sepolia.etherscan.io/tx/0x3d9f9a80025aaa2fae13894d762d83648749e20347aefb2bacd35a25cc061623) | 12244559 | 204600 | 10 | 2046000 / 0.000000000002 | 1116.1 |
| `deploy_registry` | [`0xf4b941dd...3d1a95`](https://sepolia.etherscan.io/tx/0xf4b941ddf43ab3eb9232f64917c7b7d4d81ab1ebf818c6c37b2286fd8b3d1a95) | 12244560 | 8579596 | 10 | 85795960 / 0.000000000086 | 1097.9 |
| `add_publisher` | [`0xcadd6b7e...ceef89`](https://sepolia.etherscan.io/tx/0xcadd6b7e4edd58d91d883e80c03ab938735902e19848dcbd1c764b42f0ceef89) | 12244565 | 129581 | 10 | 1295810 / 0.000000000001 | 1045.5 |
| `publish_0` | [`0x9338f641...be885a`](https://sepolia.etherscan.io/tx/0x9338f641fb7ad7cd514b32c635ba96cfc0a37243f66a489d7c6b74aa58be885a) | 12244566 | 358439 | 10 | 3584390 / 0.000000000004 | 1017.3 |
| `publish_1` | [`0x067de166...0831ee`](https://sepolia.etherscan.io/tx/0x067de166352ae273aa442ac43ca0726edeaf5b6a2a71ecf5a0ddda2bc50831ee) | 12244567 | 260519 | 10 | 2605190 / 0.000000000003 | 1005.4 |
| `revoke_0` | [`0x36dd5499...e72586`](https://sepolia.etherscan.io/tx/0x36dd549995babd702edbfca8afa218a1cb8fd372e4df603a522652086ce72586) | 12244568 | 40935 | 10 | 409350 / 0.000000000000 | 993.5 |

Примечание по газу: живая сеть Sepolia работает по правилам Glamsterdam (EIP-8037). Расход газа в живой сети совпал с замерами этапа 5 (`hardfork = "amsterdam"`): `add_publisher = 129 581` (этап 5: `129 581`), `publish_0 = 358 439` (этап 5: `358 391`), `publish_1 = 260 519` (этап 5: `260 519`), `revoke_0 = 40 935` (этап 5: `40 923`).

### Чтение записи одним `eth_call` через публичный RPC (`sepolia-eth-call-read.txt`)

- Индекс `0` (`getAssessment(11155111, 0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238, 0)`):
  - ожидаемый `reportHash`: `0x94ccdd0cfb91f493abfdf69101ea0b285c78eb5fbc5db6c6bba720153db76f24` - **совпал**
  - `publisher`: `0xAD4D35267F4eD1E41fC31079B42445ED2E4a3DeD`, `observedBlock`: `12244565`, `methodVersion`: `1`, `riskLevel`: `2`, `revokeReason`: `1`
- Индекс `1` (`getAssessment(11155111, 0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238, 1)`):
  - ожидаемый `reportHash`: `0xcf00c2163c06598ca467366eecb2d4ef88e8ff7b21e16ff08e59eb43b12c6ae3` - **совпал**
  - `publisher`: `0xAD4D35267F4eD1E41fC31079B42445ED2E4a3DeD`, `observedBlock`: `12244566`, `methodVersion`: `1`, `riskLevel`: `3`, `revokeReason`: `0`

## 2. Solana Devnet (`solana:EtWTRABZaYq6iMfeYKouRu166VU2xqa1`) - остановлено при первом отказе RPC (`HTTP 429`)

- Публичный RPC: `https://api.devnet.solana.com`
- Выполненная транзакция до отказа RPC:

| Операция | Подпись | Слот | CU | Комиссия (лампорты / SOL) | Время до `finalized`, с |
| --- | --- | ---: | ---: | ---: | ---: |
| `transfer_to_payer` | [`2MZPtuGTnH...PLHSfs`](https://explorer.solana.com/tx/2MZPtuGTnHF8o7u5n5wC3pGQR4vgWyYMtiBtSaGHeErDUAzpepj5PfDFvuWoNtAddFidp3grb3saUcH1a4PLHSfs?cluster=devnet) | 528003836 | 150 | 5000 / 0.000005000 | 1.282 |

- Причина остановки: после отправки второго перевода (`0.05 SOL` администратору) публичный RPC `https://api.devnet.solana.com` вернул `HTTP Error 429: Too Many Requests` на запросе `getSignatureStatuses`. По правилу «при первом отказе крана, RPC или сверки остановись и сообщи, не повторяй» выполнение части Solana остановлено без повторов.
- Не выполнены в Solana devnet (ждут выделенный devnet RPC URL или указание автора): проверка/доотправка переводов администратору и издателю, сборка `solana-verify`, развёртывание `6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM`, `initialize` (`chain_id = 103`), файл `deployments/solana-EtWTRABZaYq6iMfeYKouRu166VU2xqa1.json`, `add_publisher`, `register_subject`, 2x `publish`, `revoke`, чтение `getAccountInfo`.
