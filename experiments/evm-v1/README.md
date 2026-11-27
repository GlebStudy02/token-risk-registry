# Паспорт прогонов этапа 1 (Solidity, evm-v1)

- Дата: 2026-11-27
- Коммит проверяемого кода: `0b40b61700894fc7e87d60258108a440839e3b3f`
- Профиль сборки: `solc = "0.8.39"`, `evm_version = "osaka"`, `optimizer = true`, `optimizer_runs = 200`, `isolate = true`
- Зависимости: `openzeppelin-contracts v5.7.0` (`cab19933`), `forge-std v1.17.0` (`f3dae6e`)
- Зерно фаззинга и инвариантов: `0x53706563747265526567697374727931` (`fuzz.runs = 1000`, `invariant.runs = 256`, `invariant.depth = 50`)
- Инструменты:
  - `forge Version: 1.10.1`
  - `anvil Version: 1.10.1`
  - `cast Version: 1.10.1`
  - `solc Version: 0.8.39+commit.ce47f2c8.Linux.g++`
  - `slither 0.11.6`
  - `aderyn 0.6.8` (собран из архива исходников релиза `aderyn-v0.6.8`, так как Cyfrin отозвала бинарные установщики)

## Сохранённые прогоны

| Файл | Команда запуска (из `evm/`) | Итог |
| --- | --- | --- |
| `forge-test.txt` | `forge test -vv` | 57/57 тестов пройдено (44 модульных О1-О10 + Б11, 12 газовых, 10 инвариантов I1-I10 на 256 прогонах / 12 800 вызовов) |
| `forge-coverage.txt` | `forge coverage --report summary` | `src/AssessmentRegistry.sol`: 100.00% строк (99/99), 100.00% выражений (93/93), 100.00% ветвей (26/26), 100.00% функций (15/15) |
| `forge-snapshot.txt`, `forge-snapshot-check.txt` | `forge snapshot --check` | Совпадает с `evm/.gas-snapshot`. Стоимость `publish` (Osaka, `isolate = true`): 1-я запись - 100 431 газ, 100-я - 83 367 газ, 1000-я - 83 379 газ (порог НФ1 <= 100 000 газ соблюдён) |
| `slither.txt` | `slither . --exclude-dependencies` | 102 детектора, 1 информационное срабатывание (`pragma`), не исправлялось и не подавлялось |
| `aderyn.txt`, `aderyn-report.md` | `aderyn . --output ../experiments/evm-v1/aderyn-report.md` | 88 детекторов, 0 High, 1 Low (`L-1: Centralization Risk`, 5 мест), не исправлялось и не подавлялось |
