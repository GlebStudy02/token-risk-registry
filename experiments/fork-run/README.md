# Паспорт сквозного прогона на копиях основной сети (`experiments/fork-run/`)

- Дата и время: `2026-12-01` (`08:00:03–08:02:58 UTC`, `11:00:03–11:02:58 MSK`)
- Идентификатор прогона: `fork-2026-12-01T08-00-03-098Z`
- Базовый коммит реестра (`token-risk-registry`): `760bbb4`
- Артефакты реестра:
  - интерфейс `1.0.0`
  - EVM `abiSha256`: `ffd2cb0d505791b4501f3b3f86c2df08ca4eb8ddd4190d3da48b36bdf5fb6c1c`
  - Solana `idlSha256`: `452877690d5d1d79a165977cd2e5b569a8c17df7f149177bbc93bcd0b4170b2c`
  - Solana воспроизводимый бинарник `assessment_registry.so` (`executableSha256`): `c4feb372791f72c098b9920c7337e2a4d8ebca8a1c9b11386e9d9ca57c56c092`
- Среда и инструменты: Windows x64, `anvil 1.10.1`, `forge 1.10.1`, `cast 1.10.1`, `solana-cli 4.1.2 (Agave)`, `surfpool 1.8.0`, Node.js
- Режим запуска: сквозной прогон в режиме `--fork` против локальных копий основной сети Ethereum (`Anvil`, `--chain-id 31337`, явный `--fork-block-number` на `finalized`-блоке, `--compute-units-per-second 100`, `--accounts 0`, `--no-bal`, `--no-fork-node-info`, без `--no-rate-limit`) и Solana (`Surfpool`, `--airdrop-amount 0`) через локальные сериализованные охранные прокси чтения (`<= 10 req/s`).
- Безопасность: в основную сеть Ethereum и Solana не отправлено ни одной транзакции; все подписи выполнялись свежими одноразовыми локальными ключами; адреса узлов, порты туннелей, локальные пути и ключи исключены.
- Машиночитаемый итог прогона (очищенный): [`summary.json`](summary.json).

## 1. Якоря копий основной сети

| Сеть | Параметр | Значение |
| --- | --- | --- |
| Ethereum (`eip155:1` -> локальная копия `eip155:31337`) | Финальный блок форка (`--fork-block-number`) | `26533852` |
| Ethereum | Хеш блока `26533852` | `0x56dffaa8d9389eb3deec62eda3b56d4560a71f2dd57a494aa17c6a919f63885b` |
| Solana (`mainnet-beta` -> локальная копия `solana:localnet`) | Финальный слот якоря | `476090297` |
| Solana | Высота блока (`blockHeight`) | `454102224` |
| Solana | `genesisHash` | `5eykt4UsFv8P8NJdTREpY1vzqKqZKvdpKuc147dw2N9d` |
| Solana | Начальный `finalized`-слот локальной копии | `476090275` |

## 2. Статистика запросов к источникам (`upstreamStats`)

Оба источника обслуживались только на чтение через сериализованный ограничитель (`concurrency = 1`, интервал `>= 110 мс`, предел `<= 10 req/s`) со строгими белыми списками методов.

### Ethereum (источник состояния для Anvil)

- Всего запросов к источнику: **`137`**
- Макс. частота в скользящем окне 1000 мс: **`9 req/s`** (`<= 10 req/s`)
- Отклонённых методов (`refusedMethods`): **`0`** (`[]`) - вызовов `debug_*`, `trace_*`, `txpool_*`, `eth_send*`, `anvil_*` к источнику не было
- Локально обработано без отправки на источник: `eth_getAccountInfo(-32601)`: `1` (Anvil штатно перешёл на стандартные `eth_getBalance`/`eth_getTransactionCount`/`eth_getCode`)
- Распределение запросов к источнику по методам:
  - `eth_getStorageAt`: `92`
  - `eth_getCode`: `13`
  - `eth_getBalance`: `13`
  - `eth_getTransactionCount`: `13`
  - `eth_getBlockByNumber`: `3`
  - `eth_chainId`: `2`
  - `eth_gasPrice`: `1`

### Solana (источник состояния для Surfpool)

- Всего запросов к источнику: **`35`**
- Макс. частота в скользящем окне 1000 мс: **`4 req/s`** (`<= 10 req/s`)
- Отклонённых методов (`refusedMethods`): **`0`** (`[]`) - `getProgramAccounts` и полные обходы не вызывались и не направлялись к источнику
- Локально обработано без отправки на источник: `getEpochSchedule`: `1`, `getEpochInfo` (синтезирован из `SysvarC1ock...` + `getBlock`): `1`, `getSignaturesForAddress(localProgramId)`: `1`
- Распределение запросов к источнику по методам (строго в пределах 4 разрешённых методов):
  - `getAccountInfo`: `18`
  - `getMultipleAccounts`: `12`
  - `getBlock`: `3`
  - `getGenesisHash`: `2`

## 3. Развёртывание и проверка состояния реестров в копиях

- **Ethereum (`eip155:31337`):**
  - Контракт `AssessmentRegistry`: `0x85deFAae4569f49cC1281C8bf112A5819774ED30`
  - Развёртывание: `0xabb87c2fda6dcb9aa7c09cf44bcfc304bf4fc4881ad24ae47e911caaf9a41134`, блок `26533853`
  - `addPublisher`: `0x24e4575ab5cf16f0225a9a47b9706241c0f2e81ee7e757551597bb8791639da9`, блок `26533855`
  - Живое состояние: `owner = 0x621C8b863Edc322186C842541BB7b02718ba7536`, `paused = false`, `pendingOwner = 0x0000...0000`, `publisherAuthorized = true`
- **Solana (`solana:localnet`, `chainId = 104`):**
  - Программа `assessment_registry`: `6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM`
  - `configPda`: `FJqA9wHLaBpm8Tm3QzfKNvDNmSMoS7UedmZwRVdLUsBD`, `eventAuthority`: `8vU5Xz7ixFGeN3hzcRysYzxyXM1wJq6eaW6ZNarzQDw`
  - `initialize`: `2wrvmVHtqGbgEuEdRGiqzZxdHDA7NtqEPXhJ5htuJvWyBYqcfDKJ6gMick9smWCo5cjBy9MNrVJTK8u8mhEoorE2`, слот `476090338`
  - `add_publisher`: `2RpbFUHXjG4ytEFPPeMozXkJm3gqGv2QzQmD5TU3eV1nY5iLAVGj78QmCn826sBuW65a9axPXCRUHemshErhb35b`, слот `476090370`
  - Живое состояние: `admin = 55r7rv6UrgG1UsueVESFpw2Xihzrj9F89mmukxJTyb6e`, `pendingAdmin = 1111...1111`, `paused = false`, `upgradeAuthority = FLjByQTS1SDa8635GbtK6ehM6EsuWwYs7QyKQePVawZM`, `publisherActive = true`

## 4. Оценка (`disclose = false`) и публикация 8 реальных токенов

### Ethereum (наблюдение на блоке `26533855`)

| Токен | Адрес | `level` | Выявленные флаги сигналов | Блок публикации | `gasUsed` | Транзакция | Верификация GET/POST |
| --- | --- | ---: | --- | ---: | ---: | --- | --- |
| USDC | `0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48` | 0 | `unreadable` | `26533858` | `100455` | `0xfb83375c...ddb5f25` | `true` / `true` |
| USDT | `0xdac17f958d2ee523a2206206994597c13d831ec7` | 0 | `holderTokensSeizable`, `supplyOrFeeMutable`, `transfersBlockable` | `26533861` | `100467` | `0x37d6f224...151fcb0` | `true` / `true` |
| WETH | `0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2` | 0 | `unreadable` | `26533864` | `100467` | `0xb03eb284...e2a237` | `true` / `true` |
| DAI | `0x6b175474e89094c44da98b954eedeac495271d0f` | 0 | `supplyOrFeeMutable` | `26533867` | `100467` | `0xa0f6875d...5dd9a1` | `true` / `true` |

### Solana (SPL Token и Token-2022)

| Токен | Mint | `level` | Слот наблюдения | Выявленные флаги сигналов | `cuLimit` | Комиссия / рента (лампорты) | Подпись | Верификация GET/POST |
| --- | --- | ---: | ---: | --- | ---: | --- | --- | --- |
| USDC | `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v` | 0 | `476090383` | `supplyOrFeeMutable`, `transfersBlockable` | `49989` | `10001` / `2225040` | `5PNCXuBk...D7hVrzK` | `true` / `true` |
| wSOL | `So11111111111111111111111111111111111111112` | 0 | `476090388` | нет | `40614` | `10001` / `2225040` | `3Q52wdCe...f1ZppTmV` | `true` / `true` |
| BONK | `DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263` | 0 | `476090388` | нет | `53739` | `10001` / `2225040` | `47KxPxeM...XQJdYDkW` | `true` / `true` |
| PYUSD | `2b1kV6DkPAnxd5ixfnxCpjxmKwqjjaYmCZfHsFu24GXo` | 0 | `476090390` | `codeUpgradeable`, `holderTokensSeizable`, `supplyOrFeeMutable`, `transfersBlockable` | `40614` | `10001` / `2225040` | `2YVgbDFc...onpZadUB` | `true` / `true` |

## 5. Governance, декодирование событий, верификация и наблюдатели

- **Управление (`pause()` / `unpause()`):**
  - Ethereum: `pause` в блоке `26533870` (`0xdf1b4989...71240edb`), `unpause` в блоке `26533871` (`0x83f7b75f...314b1ab`).
  - Solana: `pause` в слоте `476090793` (`2hfKTnSW...SsMtEzR`), `unpause` в слоте `476090824` (`2vQWbUZs...2weGTnej`).
- **Декодирование событий:**
  - EVM: `7` строк (`PublisherAdded: 1`, `AssessmentPublished: 4`, `Paused: 1`, `Unpaused: 1`), `0` отказов (`refusals = 0`).
  - Solana (`emit_cpi` self-CPI): `11` событий (`PublisherAdded: 1`, `SubjectRegistered: 4`, `AssessmentPublished: 4`, `Paused: 1`, `Unpaused: 1`).
- **Верификация записей (GET по хранилищу отчётов + POST по каноническому телу):**
  - Все `4/4` записей EVM подтверждены на финальном блоке `26533871` (`getValid = true`, `postValid = true`, `level = 0`).
  - Все `4/4` записей Solana подтверждены на финальном слоте `476090885` (`getValid = true`, `postValid = true`, `level = 0`).
- **Наблюдатели (governance-оповещения):**
  - EVM (`26533853..26533871`, `8` логов): `4` оповещения (`OwnershipTransferred`, `PublisherAdded`, `Paused`, `Unpaused`), `0` `unknown_publisher`, `wrongEmitter = 0`.
  - Solana (`8` транзакций): `4` оповещения (`OwnershipTransferred`, `PublisherAdded`, `Paused`, `Unpaused`), `0` `unknown_publisher`, `otherProgram = wrongAuthority = wrongInvoker = failedTx = 0`.

## 6. Причины повторных запусков перед успешным прогоном

В соответствии с правилом 5 `experiments/README.md` фиксируются две прерванные попытки того же дня до успешного прогона `fork-2026-12-01T08-00-03-098Z`:

1. `fork-2026-12-01T07-54-22-976Z` (блок `26533822`, слот `476088707`): истёк 15-секундный таймаут ожидания старта Anvil при загрузке полного блока основной сети; таймаут ожидания увеличен до 90 с (наравне с Surfpool).
2. `fork-2026-12-01T07-55-56-924Z` (блок `26533822`, слот `476089145`): Anvil и Surfpool развернули оба реестра, все 4 токена EVM были оценены (`81` запрос, пик `9 req/s`), но на первом чтении `getAccountInfo` в Solana локальный Surfpool вернул `-32603`. Причина - разбор ответа через `JSON.parse` в локальном охранном прокси округлял `rentEpoch = 18446744073709551615` (`u64::MAX`) до `18446744073709552000`, ломая десериализацию `u64` в Surfpool. Прокси переведён на побайтную пересылку сырого текста JSON-ответа без переразбора, после чего прогон `fork-2026-12-01T08-00-03-098Z` завершился полностью (`PASS`).
