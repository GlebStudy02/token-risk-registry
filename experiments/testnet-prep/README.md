# Подготовка развёртывания в тестовых сетях (`testnet-prep`)

- Дата: 2026-11-27
- Базовый коммит: `9e12590` (`main`)
- Состояние: **только подготовка и сухие проверки (`--check`), транзакции в тестовые сети не отправлялись**. Фактическое развёртывание (`--execute`) выполняется только после явного «go» автора.

## 1. Ключи и переменные окружения

- Ключи для 4 ролей (развёртывание, плательщик, администратор стенда, издатель) в Sepolia и Solana devnet сгенерированы на стенде вне репозитория:
  - Sepolia: зашифрованное хранилище Foundry (`cast wallet import`, права доступа `600`, парольный файл вне репозитория).
  - Solana devnet: ключевые пары `solana-keygen` вне репозитория (права `600`) и копия ключа программы `assessment_registry` (`6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM`, адрес в devnet свободен: `getAccountInfo` вернул `null`).
- В репозиторий добавлены только имена переменных в `.env.example` (без ключей, адресов и секретов).
- Попытка `solana airdrop` (2 SOL и 1 SOL) на публичном RPC devnet отклонена по ограничению частоты (`rate limit`), баланс devnet-адресов 0 SOL - требуется пополнение до запуска `--execute`.

## 2. Подготовленные сценарии развёртывания и сверки исходного кода

### Ethereum Sepolia (`deployments/eip155-11155111.json`)

- Сценарий: `evm/script/deploy-sepolia.sh` (по умолчанию `--check` без `--broadcast`; для реального запуска - `--execute`).
- Переиспользует стандартный сценарий `evm/script/deploy.sh` (`forge script script/DeployAssessmentRegistry.s.sol:DeployAssessmentRegistry`):
  - проверяет `chainId == 11155111` и ненулевой баланс развёртывателя;
  - после развёртывания проверяет живое состояние на RPC (`owner == INITIAL_ADMIN`, `paused == false`, `pendingOwner == 0x0`, байткод не пустой);
  - записывает `deployments/eip155-11155111.json` по формату `spectre.registry-deployment/1` (`chain: "eip155:11155111"`, `registryChainId: "11155111"`, `implementation: null`, `abiSha256: ffd2cb0d505791b4501f3b3f86c2df08ca4eb8ddd4190d3da48b36bdf5fb6c1c`) и валидирует поля через `jq`;
  - запускает сверку исходного кода через **Sourcify**: `forge verify-contract <REGISTRY> src/AssessmentRegistry.sol:AssessmentRegistry --chain-id 11155111 --verifier sourcify --constructor-args <encoded INITIAL_ADMIN> --watch`.
- Итог сухого прогона `--check` (только чтение, 0 транзакций): симуляция `DeployAssessmentRegistry` прошла на Sepolia (`chain_id = 11155111`, `paused = false`, `abiSha256` совпал, оценка газа с буфером скрипта 11 153 474, ~0.00001 ETH).

### Solana Devnet (`deployments/solana-EtWTRABZaYq6iMfeYKouRu166VU2xqa1.json`)

- Сценарий: `solana/scripts/deploy-devnet.sh` (по умолчанию `--check` без отправки транзакций; для реального запуска - `--execute`).
- Переиспользует схему локального развёртывания (`anchor program deploy` + `cargo test --test test_deploy_localnet -- --ignored` с поддержкой раздельного плательщика `SOLANA_PAYER_PATH`):
  - проверяет `getGenesisHash` (`EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG`), `registryChainId = 103`, `idlSha256` (`452877690d5d1d79a165977cd2e5b569a8c17df7f149177bbc93bcd0b4170b2c`);
  - собирает воспроизводимый бинарник через `solana-verify 0.5.2`, разворачивает программу и сразу вызывает `initialize(initial_admin, 103)` с живой проверкой аккаунта `Registry` (`owner`, `admin`, `pending_admin == default`, `paused == false`, `chain_id == 103`, `bump`);
  - записывает `deployments/solana-EtWTRABZaYq6iMfeYKouRu166VU2xqa1.json` по формату `spectre.registry-deployment/1`;
  - сверяет хеш развёрнутого байткода через `solana-verify get-program-hash` с `solana-verify get-executable-hash` и выводит команду публикации PDA верификации `solana-verify verify-from-repo`.
- Итог сухого прогона `--check` (только чтение, 0 транзакций): `genesisHash` подтверждён, `program_id` свободен в devnet, `idlSha256` совпал, `solana-verify 0.5.2` установлен.
