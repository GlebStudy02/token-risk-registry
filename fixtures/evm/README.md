# Записанные транзакции Ethereum для тестов декодера платформы (`fixtures/evm/`)

- Дата генерации: 2026-11-27
- Базовый коммит репозитория (код `AssessmentRegistry`): `e53ef0160bf9fead4c7b75f88bafe7142ddb8032`
- Инструменты: `anvil Version: 1.10.1`, `solc Version: 0.8.39+commit.ce47f2c8.Linux.g++`
- Адрес реестра на Anvil (`eip155:31337`): `0x5fbdb2315678afecb367f032d93f642f64180aa3` (см. `deployments/eip155-31337.json`, `abiSha256`: `ffd2cb0d505791b4501f3b3f86c2df08ca4eb8ddd4190d3da48b36bdf5fb6c1c`)
- Команда воспроизведения (из корня репозитория):
  ```bash
  ./fixtures/evm/generate.sh
  ```

## Формат файлов

Для каждого сценария `<name>` сохранены два файла:
- `<name>.receipts.json` - сырой JSON-RPC ответ `eth_getBlockReceipts` для блока с транзакцией;
- `<name>.expected.json` - ожидаемый результат для декодера платформы (`registry`, `txHash`, `blockNumber`, `blockHash`, `accept`, `rejectReason`, `expectedEvents`), сформированный напрямую из аргументов, отправленных сценарием `generate.sh`.

## Перечень фикстур

| Файл | Операция / сценарий | Ожидаемое решение декодера | События / причина отказа |
| --- | --- | --- | --- |
| `01-add-publisher` | О4: добавление издателя | принять | `PublisherAdded` |
| `02-publish-first` | О2: первая публикация по токену (индекс 0) | принять | `AssessmentPublished` |
| `03-publish-history` | О2: публикация в токен с историей (индекс 1) | принять | `AssessmentPublished` |
| `04-revoke-by-publisher` | О3: отзыв издателем (индекс 0, причина 1) | принять | `AssessmentRevoked` |
| `05-pause` | О6: включение паузы | принять | `Paused` |
| `06-revoke-by-admin` | О3: отзыв администратором на паузе (индекс 1, причина 3) | принять | `AssessmentRevoked` |
| `07-unpause` | О7: снятие паузы | принять | `Unpaused` |
| `08-remove-publisher` | О5: удаление издателя | принять | `PublisherRemoved` |
| `09-transfer-ownership` | О8: назначение преемника | принять | `OwnershipTransferStarted` |
| `10-accept-ownership` | О9: принятие прав преемником | принять | `OwnershipTransferred` |
| `11-reject-wrong-emitter` | Отказ: событие `AssessmentPublished` с той же сигнатурой от приманки `fixtures/evm/decoy/DecoyEmitter.sol` | отклонить | `wrong_emitter` |
| `12-reject-reverted-tx` | Отказ: отменённая транзакция (`status: 0x0`) к реестру | отклонить | `reverted_transaction` |
