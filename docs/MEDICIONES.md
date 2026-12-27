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
  usar BLE sólo durante la configuración inicial, como ya prevé el plan. Hay que medir si al apagarlo
  se recupera la RAM.
- El C3 tiene otra memoria. **Estos números de RAM no valen para él.**

### Qué no cubre

- Ningún celular se conectó por BLE, y el WiFi no se unió a una red real.
- La placa es servidor y cliente a la vez, así que la carga gasta más RAM que en el uso real.
- No se ajustó nada para ahorrar: opciones de ESP-IDF, nivel de log ni tamaño de pilas.

## Cómo repetirlo

Con el entorno de ESP-IDF activo. `flash.sh` borra lo que tenga la placa.

```bash
tools/build.sh esp32 web-ble
tools/flash.sh esp32 PUERTO web-ble
python tools/monitor.py PUERTO --until DONE
```

El código es [`probe_web.rs`](../firmware/examples/probe_web.rs).
