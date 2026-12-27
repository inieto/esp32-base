# Mediciones de la fase 1

Cuánta flash y RAM consumen las funciones base, para decidir si Matter entra en el C3
([ADR 0004](adr/0004-matter-first.md)). Las metas son 15 % de la partición libre y 40 KB de RAM libres
en el peor momento.

## 1. WiFi + web + BLE (2026-12-27)

### Flash

Partición de 1920 KiB. Con el 15 % reservado, el máximo es 1632 KiB. Sólo compilado, salvo el ESP32.

| Chip | Mínimo | WiFi + web | WiFi + web + BLE | Queda hasta el máximo |
|---|--:|--:|--:|--:|
| C3 | 336 | 1003 | 1228 | 404 |
| ESP32 | 337 | 969 | 1169 | 463 |
| S3 | 360 | 960 | 1158 | 474 |

### RAM en un ESP32-WROOM-32

RAM interna libre, en bytes.

| Etapa | WiFi + web | WiFi + web + BLE |
|---|--:|--:|
| Arranque | 270 184 | 220 984 |
| WiFi, como cliente y punto de acceso | 208 968 | 159 772 |
| Servidor web | 198 460 | 149 264 |
| BLE anunciándose | – | 110 968 |
| **Mínimo con carga** | **164 116** | **76 704** |
| Bloque libre más grande al final | 110 592 | 102 400 |

Carga: 30 segundos de pedidos de 8 KB, de a tres. Se respondieron 756 de 756 sin BLE y 702 de 702 con
BLE, sin reinicios.

### Qué dice

- BLE cuesta unos 87 KB de RAM (49 desde el arranque y 38 al encenderlo) y 200 KiB de flash.
- `rs-matter` declara unos 80 KB de RAM. **Con web, BLE y Matter a la vez no alcanzaría en este chip**:
  el mínimo ya es de 77 KB.
- Sin BLE el mínimo es de 164 KB: quedarían unos 84 KB, por encima de la meta. La salida probable es
  usar BLE sólo durante la configuración inicial, como ya prevé el plan.
- El C3 tiene otra memoria. **Estos números de RAM no valen para él.**

### Qué no cubre

- Ningún celular se conectó por BLE, y el WiFi no se unió a una red real.
- La placa es servidor y cliente a la vez, así que la carga gasta más RAM que en el uso real.
- No se ajustó nada para ahorrar: opciones de ESP-IDF, nivel de log ni tamaño de pilas.

## 2. Apagar BLE (2026-12-27)

En el mismo ESP32, después de la carga con BLE.

| Etapa | RAM libre |
|---|--:|
| BLE encendido | 110 792 |
| Apagado | 163 672 |
| Encendido otra vez | 110 720 |
| Apagado otra vez | 163 672 |
| Liberado con `esp_bt_mem_release` | 192 280 |
| **Mínimo con carga, ya liberado** | **157 500** |

- **Apagarlo devuelve 53 KB y se puede volver a encender**, sin pérdidas en dos ciclos.
- Liberarlo devuelve otros 29 KB, pero BLE no vuelve hasta reiniciar.
- Propuesta: BLE apagado en uso normal y encendido al pedir el emparejamiento. Liberarlo sólo si hace
  falta la RAM; en ese caso, el emparejamiento reinicia el equipo.

## 3. WiFi + web + MQTT con TLS (2026-12-27)

En el mismo ESP32, sin BLE, conectado a una red real y a un broker en la Mac, con certificado RSA de
2048 bits validado.

| Etapa | RAM libre |
|---|--:|
| WiFi conectado | 213 920 |
| Servidor web | 203 388 |
| MQTT conectado | 163 748 |
| Mínimo durante la conexión TLS | 156 984 |
| **Mínimo con carga** | **126 128** |

Carga: 20 segundos con 444 de 444 pedidos web respondidos y 148 de 148 mensajes confirmados. La
conexión TLS tardó 0,6 s. La imagen ocupa 1067 KiB, 98 más que sin MQTT.

- MQTT con TLS cuesta unos 40 KB de RAM mientras está conectado.

## Estimación para Matter en el ESP32

Resta los 80 KB que declara `rs-matter` al mínimo medido. **Es una cuenta, no una medición.**

| Combinación | Mínimo medido | Con Matter | Meta de 40 KB |
|---|--:|--:|:-:|
| Web, con BLE liberado | 157 | 77 | ✅ |
| Web + MQTT con TLS, sin BLE | 126 | 46 | ✅ justo |
| Web + BLE | 77 | −3 | ❌ |

Lo crítico es el momento de agregar el equipo a Google Home, que usa Matter, WiFi y BLE a la vez. Ahí
la web tendrá que estar apagada o reducida.

## Cómo repetirlo

Con el entorno de ESP-IDF activo. `flash.sh` borra lo que tenga la placa.

```bash
tools/build.sh esp32 web-ble
tools/flash.sh esp32 PUERTO web-ble
python tools/monitor.py PUERTO --until DONE
```

Para MQTT hacen falta `private/wifi.env`, con `WIFI_SSID` y `WIFI_PASS`, y el broker de prueba:
`tools/mqtt_broker.sh IP_DE_LA_MAC`. **La clave de WiFi queda dentro de la imagen**: al terminar hay que
borrar la placa y `firmware/target/mqtt-*`.

El código está en [`firmware/examples`](../firmware/examples).
