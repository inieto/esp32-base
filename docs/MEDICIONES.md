# Mediciones de la fase 1

Cuánta flash y RAM consumen las funciones base, para decidir si Matter entra en el C3
([ADR 0004](adr/0004-matter-first.md)). Las metas son 15 % de la partición libre y 40 KB de RAM libres
en el peor momento.

## 1. WiFi + web + BLE (2026-12-27)

### Flash

Partición de 1920 KiB. Con el 15 % reservado, el máximo es 1632 KiB. El S3 sólo está compilado.

| Chip | Mínimo | WiFi + web | WiFi + web + BLE | Queda hasta el máximo |
|---|--:|--:|--:|--:|
| C3 | 195 | 858 | 1085 | 547 |
| ESP32 | 187 | 816 | 1017 | 615 |
| S3 | 210 | 809 | 1008 | 624 |

Son entre 143 y 153 KiB menos que en la primera medición. `std` ya no incluye su lector de símbolos,
que en la placa no encuentra nada, y los mensajes de log de depuración quedan fuera de la imagen. La
RAM de las secciones 1 a 3 se midió antes de ese cambio.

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
- El C3 tiene otra memoria: sus números están en la sección 5.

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

## 4. Matter (2026-12-27)

Una luz con `rs-matter` y la identidad de prueba. **Todavía no se agregó a Google Home**: la placa se
anuncia y espera.

### Flash

| Chip | Matter + web, sin BLE | Matter + web + BLE | Libre | Meta: 15 % |
|---|--:|--:|--:|:-:|
| C3 | – | 1611 | 16 % | ✅ justo |
| ESP32 | 1424 | 1602 | 17 % | ✅ |

En el S3, con una optimización menor (`opt-level = "s"`), ocupa 1600 KiB: 17 % libre. En el C3 esa
misma opción deja 13 %, por eso se usa `"z"`. El S3 sólo está compilado.

### RAM en el ESP32

| Momento | Libre | Mínimo con carga web | Meta: 40 KB |
|---|--:|--:|:-:|
| Uso normal: Matter + web, sin BLE | 107 468 | 72 972 | ✅ |
| Emparejando, primero BLE y después WiFi, sin web | 73 700 | – | ✅ |
| Emparejando, BLE y WiFi a la vez, sin web | 38 420 | – | ❌ por poco |
| Emparejando, BLE y WiFi a la vez, con web | 27 656 | 320 | ❌ |

- La carga fue de 20 segundos: 495 de 495 pedidos en uso normal y 78 de 78 durante el emparejamiento.
  En tres corridas de este último caso el mínimo fue de 152 a 1256 bytes: **está al borde de fallar**.
- **La web tiene que estar apagada durante el emparejamiento.**
- La pila de Matter ocupa 71 KB (83 KB si empareja en serie) y el resto son tareas y conexiones.
- Emparejar en serie deja más margen, pero `rs-matter` avisa que Alexa no lo admite. Falta probar si
  Google Home sí.

### Qué no cubre

- Falta la RAM durante un emparejamiento real y con un hogar conectado, que suma sesiones cifradas.
- El uso normal se midió sin unirse a una red y con una imagen sin BLE. En la imagen completa hay que
  liberar la memoria de BLE después de emparejar (sección 2).
- Matter y MQTT a la vez. Restando los 40 KB de MQTT al mínimo quedarían 33 KB, por debajo de la meta.
  **Es una cuenta, no una medición.**

## 5. RAM en un ESP32-C3 (2026-12-28)

Placa con ESP32-C3 revisión 0.4 y 4 MB de flash. RAM interna libre, en bytes. Cada carga dura 20
segundos y se respondieron todos los pedidos, salvo donde se indica.

| Situación | Libre | Mínimo con carga web | Meta: 40 KB |
|---|--:|--:|:-:|
| WiFi + web | 194 696 | 161 932 | ✅ |
| WiFi + web + BLE | 101 636 | 68 864 | ✅ |
| Lo mismo, con BLE ya apagado | 167 932 | 135 116 | ✅ |
| WiFi + web + MQTT con TLS, sin BLE | 159 552 | 111 048 | ✅ |
| Uso normal: Matter + web, sin BLE | 104 416 | 71 576 | ✅ |
| Emparejando, primero BLE y después WiFi, sin web | 60 464 | – | ✅ |
| Emparejando, BLE y WiFi a la vez, sin web | 22 432 | – | ❌ |
| Emparejando, BLE y WiFi a la vez, con web | 11 640 | se cuelga | ❌ |

- **En uso normal el C3 rinde casi como el ESP32**: 72 KB libres contra 73.
- **Emparejar con BLE y WiFi a la vez no cumple la meta**: deja 22 KB, contra 38 en el ESP32. Con la web
  cargada se colgó en dos de dos intentos, sin error ni reinicio.
- Apagar BLE devuelve 66 KB.
- MQTT con TLS se midió en una red real: 375 de 375 pedidos y 125 de 125 mensajes confirmados. La
  conexión tardó 0,8 s. Cuesta 40 KB conectado, y el mínimo con carga baja 51 KB.
- Matter y MQTT a la vez dejarían entre 20 y 32 KB, por debajo de la meta. **Es una cuenta, no una
  medición.**
- El C3 cumple las dos metas sólo si empareja en serie, primero BLE y después WiFi. **Falta comprobar que
  Google Home lo admita.** De eso depende la decisión del [ADR 0004](adr/0004-matter-first.md).
- Valen los límites de la sección 4: no hubo un emparejamiento real.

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

Para Matter las variantes son `matter`, `matter-operational` y `matter-serial`.

El código está en [`firmware/examples`](../firmware/examples) y [`probes/matter`](../probes/matter). El que
apaga y enciende BLE (sección 2) está en el commit `a69b1a6`.
