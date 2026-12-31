# SP Linux: пакеты

Источник обновлений SP Linux, дистрибутива на базе Debian 13. В этой ветке только готовые пакеты `sp-*` и их подпись. Исходный код: [ветка main](https://github.com/Khann777/sp-linux).

## Что это
SP Linux берёт пакеты и APT от Debian и добавляет свой рабочий стол, настройки, установщик программ и обновления со снимком системы. Сделан для личного использования, поэтому поддержка не обещается.

| Пакет | Что внутри |
|---|---|
| `sp-base` | имя системы, загрузчик, источники пакетов |
| `sp-shell` | рабочий стол, настройки, SP Install |
| `sp-daemon` | системная служба: обновления, снимки, программы, пользователи |
| `sp-desktop` | список программ рабочего стола |
| `sp-installer` | установщик, после установки удаляется |

## Как подключить
В установленной SP Linux источник уже подключён: новые версии приходят в «Настройки», раздел «Обновления».

Вручную (только Debian 13 amd64):

```sh
sudo wget -O /usr/share/keyrings/sp-linux.asc https://raw.githubusercontent.com/Khann777/sp-linux/packages/sp-linux.asc
sudo tee /etc/apt/sources.list.d/sp-linux.sources <<END
Types: deb
URIs: https://raw.githubusercontent.com/Khann777/sp-linux/packages
Suites: stable
Components: main
Architectures: amd64
Signed-By: /usr/share/keyrings/sp-linux.asc
END
sudo apt update
```

Пакеты рассчитаны на установку с образа SP Linux. На обычном Debian они меняют имя системы и загрузчик, поэтому пробуйте их в виртуальной машине.

## Подпись
Отпечаток ключа `SP Linux Archive Signing Key`:

```
5A9F 6F86 4D82 4437 673B  BB97 75A0 CEC8 CAA9 E96A
```

APT сам проверяет подпись и не примет подменённый пакет.

## Лицензии
Лицензия для собственного кода SP Linux пока не выбрана; готовые пакеты можно свободно скачивать и использовать. Библиотеки Rust внутри `sp-daemon` распространяются под своими свободными лицензиями, их тексты лежат в пакете: `/usr/share/doc/sp-daemon/rust-libraries.txt.gz`.
