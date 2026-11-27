# Записанные транзакции Solana для тестов декодера платформы (`fixtures/solana/`)

- Дата генерации: 2026-11-27
- Базовый коммит репозитория (код `assessment_registry`): `551250b7526d2aa7503db25569556075c05880f1`
- Инструменты: `surfpool 1.8.0` (`--offline --no-tui --no-deploy`), `solana-cli 4.1.2 (src:182084b8; feat:c763ae0a, client:Agave)`, `anchor-cli 1.2.2`
- Программа реестра (`solana:localnet`, `registryChainId = "104"`): `6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM` (см. `deployments/solana-localnet.json`, `genesisHash`: `6MzSK79EsmEjuq4jxu36m39Rty6Lfz91PjUD8EZjy2Sn`, `idlSha256`: `452877690d5d1d79a165977cd2e5b569a8c17df7f149177bbc93bcd0b4170b2c`)
- Команда воспроизведения (из корня репозитория):
  ```bash
  ./fixtures/solana/generate.sh
  ```

## Формат файлов

Для каждого сценария `<name>` сохранены два файла:
- `<name>.tx.json` - сырой JSON-RPC ответ `getTransaction` (`encoding: "json"`, `maxSupportedTransactionVersion: 0`);
- `<name>.expected.json` - ожидаемый результат для декодера платформы (`programId`, `configPda`, `eventAuthority`, `genesisHash`, `signature`, `slot`, `blockHash` из `getBlock` по слоту транзакции, `accept`, `rejectReason`, `expectedEvents`), сформированный напрямую из входных параметров генератора `fixtures/solana/generator/`.

## Перечень фикстур

| Файл | Операция / сценарий | Ожидаемое решение декодера | События / причина отказа |
| --- | --- | --- | --- |
| `01-add-publisher` | О4: добавление издателя | принять | `PublisherAdded` |
| `02-register-subject` | О2а: создание аккаунта токена (`Subject`) | принять | `SubjectRegistered` |
| `03-publish-first` | О2: первая публикация по токену (индекс 0) | принять | `AssessmentPublished` |
| `04-publish-history` | О2: публикация в токен с историей (индекс 1) | принять | `AssessmentPublished` |
| `05-revoke-by-publisher` | О3: отзыв издателем (индекс 0, причина 1) | принять | `AssessmentRevoked` |
| `06-pause` | О6: включение паузы | принять | `Paused` |
| `07-revoke-by-admin` | О3: отзыв администратором на паузе (индекс 1, причина 3) | принять | `AssessmentRevoked` |
| `08-unpause` | О7: снятие паузы | принять | `Unpaused` |
| `09-remove-publisher` | О5: удаление издателя | принять | `PublisherRemoved` |
| `10-transfer-ownership` | О8: назначение преемника | принять | `OwnershipTransferStarted` |
| `11-accept-ownership` | О9: принятие прав преемником | принять | `OwnershipTransferred` |
| `12-reject-wrong-program` | Отказ: событие `AssessmentPublished` с тем же дискриминатором от программы-приманки `fixtures/solana/decoy/` | отклонить | `wrong_program` |
| `13-reject-failed-tx` | Отказ: неуспешная транзакция (`meta.err != null`) к программе реестра | отклонить | `failed_transaction` |
