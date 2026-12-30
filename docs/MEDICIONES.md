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

Una luz con `rs-matter` y la identidad de prueba, sin agregarla a Google Home: la placa se anuncia y
espera. El emparejamiento real está en la sección 7.

### Flash

| Chip | Matter + web, sin BLE | Matter + web + BLE | Libre | Meta: 15 % |
|---|--:|--:|--:|:-:|
| C3 | 1398 | 1608 | 16 % | ✅ justo |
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

- Un emparejamiento real en el ESP32. En el C3 está en la sección 7.
- El uso normal se midió sin unirse a una red y con una imagen sin BLE. En la imagen completa hay que
  liberar la memoria de BLE después de emparejar (sección 2).
- Matter y MQTT a la vez. Restando los 40 KB de MQTT al mínimo quedarían 33 KB, por debajo de la meta.
  **Es una cuenta, no una medición.**

## 5. RAM en un ESP32-C3 (2026-12-28)

Placa con ESP32-C3 revisión 0.4 y 4 MB de flash. RAM interna libre, en bytes. Cada carga dura 20
segundos y se respondieron todos los pedidos, salvo donde se indica.

En el C3, el código que corre desde la RAM le quita lugar a los datos. El **ajuste**
([`sdkconfig.defaults.esp32c3`](../firmware/sdkconfig.defaults.esp32c3)) pasa a la flash el de WiFi,
FreeRTOS y el heap, y baja los buffers fijos de WiFi de 10 a 6.

| Situación | Libre, sin ajuste | Mínimo con carga | Libre, con ajuste | Mínimo con carga |
|---|--:|--:|--:|--:|
| WiFi + web | 194 696 | 161 932 | – | – |
| WiFi + web + BLE | 101 636 | 68 864 | 146 244 | 113 392 |
| Lo mismo, con BLE ya apagado | 167 932 | 135 116 | 212 272 | 179 600 |
| WiFi + web + MQTT con TLS, sin BLE | 158 876 | 122 508 | 203 380 | 169 172 |
| Uso normal: Matter + web, sin BLE | 104 416 | 71 576 | 151 700 | **118 380** |
| Emparejando, BLE y WiFi a la vez, sin web | 22 432 | – | **70 096** | – |
| Emparejando, BLE y WiFi a la vez, con web | 11 640 | se cuelga | 59 304 | 26 476 |
| Emparejando, primero BLE y después WiFi, sin web | 60 464 | – | – | – |

- **El ajuste devuelve entre 44 y 48 KB** y cumple la meta de 40 KB en todos los casos, menos con la web
  cargada durante el emparejamiento. Ahí hay que apagarla.
- Ya no hace falta emparejar en serie, primero BLE y después WiFi.
- Matter y MQTT a la vez dejarían unos 65 KB. **Es una cuenta, no una medición.**
- La imagen de Matter con web y BLE ocupa 1608 KiB: 16 % libre.
- Aquí no hubo un emparejamiento real, y la tarea de Matter tenía 10 KB de pila, que no alcanzan. **Los
  números que valen para Matter son los de la sección 7.**

## 6. Velocidad por WiFi en el C3 (2026-12-28)

La carga de las secciones anteriores no sale por la antena: la placa se pide páginas a sí misma. Aquí
las pide una Mac por la red real, con MQTT conectado y la potencia de WiFi en 10 dBm. Dos vueltas sin el
ajuste y tres con él, casi todas alternadas. Los valores son promedios.

| | Sin ajuste | Con ajuste | Diferencia |
|---|--:|--:|--:|
| Página de 8 KB, mediana | 57 ms | 82 ms | 45 % más lento |
| Tres páginas a la vez, mediana por página | 84 ms | 128 ms | 53 % más lento |
| Bajada de 1 MB | 322 KiB/s | 257 KiB/s | 20 % menos |
| Subida de 1 MB | 353 KiB/s | 274 KiB/s | 22 % menos |

- Para configurar un equipo no se nota. Mandarle una imagen de 1608 KiB llevaría unos 6 segundos en
  vez de 5, sin contar la escritura en flash.

**La potencia de WiFi importa más que el ajuste.** Con los 20 dBm de fábrica y el router a −37 dBm,
fallaron tres de cuatro vueltas, con y sin el ajuste: en dos el router echó a la placa (motivo 34, faltan
confirmaciones) y en otra venció el saludo inicial (motivo 204). Con 10 dBm no hubo cortes en cinco vueltas y la bajada pasó de 82 a 257 KiB/s. Apagar el
ahorro de energía evitó los cortes en dos vueltas, pero no mejoró la velocidad. Puede ser la antena, la
cercanía o la alimentación por USB: no se distinguió. Por eso `tx_power_dbm` tiene que ser configurable.

## 7. Emparejamiento real con Google Home en el C3 (2026-12-28)

La luz maneja el LED de la placa. Se agregó desde la app Google Home, con un Google Home Mini en la
casa, el ajuste de la sección 5 y WiFi a 10 dBm. RAM interna libre, en bytes.

| Momento | Libre | Mínimo | Meta: 40 KB |
|---|--:|--:|:-:|
| Esperando, BLE encendido | 61 264 | 61 080 | ✅ |
| Emparejándose, sin web | 55 788 | 47 676 | ✅ |
| En la casa, sin BLE | 121 540 | 108 848 | ✅ |
| **En la casa, sin BLE y con la web cargada** | 111 132 | **78 396** | ✅ |
| En la casa, con BLE encendido y la web cargada | 49 240 | 14 756 | ❌ |

- **Hay que apagar BLE después de emparejar.** La placa se reinicia 15 segundos después y arranca sólo
  con WiFi. La última fila es de la versión que no lo hacía.
- El emparejamiento tardó unos 21 segundos. Después de reiniciar, el WiFi volvió en 6 segundos y Google
  Home se reconectó a los 43.
- **Los 10 KB de pila del ejemplo de `rs-matter-espidf` no alcanzan**: la placa se reinicia al firmar sus
  credenciales, y la app se queda en "Generating Matter Credentials". Con 20 KB se usaron hasta 12.
- Con BOOT apretado cinco segundos, la placa olvida la casa y el WiFi y vuelve a emparejarse. Probado en
  la placa. En la app hay que borrar la luz a mano: Google Home no se entera.
- La imagen ocupa 1625 KiB de los 1632 permitidos. Para que entrara se quitaron el WiFi con usuario y
  contraseña, los mensajes de detalle de NimBLE y la copia de `printf`: se usa la de la ROM.
- Carga web: 447 de 447 pedidos respondidos.

Falta probar: el control por voz, varios días de uso, dos hogares o apps a la vez, y Matter con MQTT.

## 8. Emparejamiento por WiFi, sin BLE, en el C3 (2026-12-29)

La placa ya tiene el WiFi cargado, como si se lo hubieran dado en una página de configuración. La imagen
no incluye BLE, y el QR indica que hay que buscarla en la red.

| | Con BLE | Sólo WiFi |
|---|--:|--:|
| Imagen, en KiB | 1626 | **1406** |
| RAM libre esperando | 61 264 | 147 760 |
| RAM libre al emparejar, mínimo | 47 676 | **134 476** |
| RAM libre en la casa con la web cargada, mínimo | 78 396 | **101 636** |
| Emparejamiento, visto desde la placa | 21 s | 10 s |
| Reinicio al terminar | sí | no |

- **Google Home la aceptó dos veces de dos con el QR leído con Google Lens.** Prende y apaga el LED desde
  la app.
- **También la aceptó con el código de 21 números**, que incluye fabricante y producto. Se copia de una
  página y se pega en la app, así que alcanza con un celular. Probado una vez.
- **Con el código de 11 números no la agregó nunca**, aunque es correcto. La app la muestra como
  dispositivo cercano y el celular la busca en la red, pero no llega a hablarle.
- **No hay enlace directo desde una página.** Un enlace `MT:` en Chrome abre SmartThings en un Samsung.
  Google Home y los servicios de Google no lo aceptan desde el navegador.
- Antes, la app se había quedado buscando sin salir. No sabemos por qué.
- Carga web: 429 de 429 pedidos respondidos.
- Probado con un solo celular.

## 9. Configuración desde la red propia del equipo

Probado el 2026-12-29 en el C3, con un solo celular (Android). La placa crea su red, la página pide el WiFi
y copia el código, y la placa se reinicia como luz de Matter.

| Paso | Tiempo |
|---|---|
| Desde "Conectar" hasta tener dirección en la red de la casa | 6 s |
| Desde el reinicio hasta tener dirección otra vez | 5 s |
| Desde el reinicio hasta terminar de emparejar con Google Home | 38 s |

- La imagen ocupa 1451 KiB (24 % libre). El mínimo de RAM interna libre al emparejar fue de 133 964 bytes.
- La variante con BLE quedó en 1628 KiB, a 4 del límite.
- **El lugar pesa más que la potencia.** Con el router a −37 o −39 dBm, la placa entró en 4 de 4 reinicios, en
  4 a 6 segundos. En otro dormitorio, a unos −50 dBm, el router muchas veces no contestó el saludo inicial
  (motivo 2). Entró en 25 segundos en 3 de 4 vueltas con 15 dBm, 1 de 1 con 12, 1 de 3 con 10 y 0 de 1 con 20:
  no alcanza para elegir otro valor.
- La librería de Matter espera 15 segundos después de cada intento sin respuesta, y una vez tardó 48 en
  entrar. Ahora la placa reintenta enseguida.

**Rescate y clave incorrecta,** probados el 2026-12-30 con una red guardada que no existe:

- A los 5 minutos la placa se reinició, probó una vez más durante 20 segundos y abrió su red. El celular
  mostró que no encontraba la red.
- Con una clave incorrecta, la red de la placa volvió a los 8 segundos, con el aviso. Con la correcta, entró
  en 6 segundos.
- Sin escribir la clave de una red que la necesita, la placa buscaba 20 segundos y aconsejaba acercarla al
  router. Ahora la página avisa que falta. Si igual lo intenta, avisa a los 5 segundos: 4 de 4 veces.

**Sin probar en la placa:** la red sin clave, otros celulares, y el ESP32 y el S3.

## 10. Cifrado de lo que guarda la placa

Probado el 2026-12-30 en el C3 con `ENCRYPTED=simulated`: eFuses simuladas y una clave de prueba. Se leyó la
partición `nvs` con un cable y se buscó la clave del WiFi.

| | Veces que aparece la clave del WiFi |
|---|---|
| Sin cifrar, como estaba | 73 |
| Cifrada | 0 |
| Cifrada, después de descifrarla en la computadora con la clave de prueba | 6 |

- La luz de Matter arrancó dos veces y entró al WiFi guardado, en 5 y 7 segundos.
- Con la eFuse vacía, el firmware se negó a abrir el almacenamiento y no grabó nada.
- El cifrado suma unos 10 KiB: la luz de Matter pasa de 1451 a 1461 KiB, y la base del C3 de 895 a 906.
- `tools/encryption_key.sh` se probó sólo con el simulador de `espefuse`, para C3 y S3.

**Sin probar:** una clave real en una eFuse, el S3, y emparejar con Google Home con el cifrado activado.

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

Con la sonda de MQTT andando, `tools/web_speed.py IP_DE_LA_PLACA` mide la velocidad desde otra máquina.

Para Matter las variantes son `matter`, `matter-operational` (sin BLE) y `matter-serial`. La segunda
crea su propia red para pedir el WiFi ([ADR 0008](adr/0008-setup-on-its-own-network.md)). `flash.sh` escribe
en la placa los datos de [`identity.ini`](../firmware/identity.ini) y sus propios códigos, y deja la etiqueta
con el QR en `private/boards/`. Google Home sólo la acepta si la cuenta tiene un proyecto en su
[consola](https://console.home.google.com/projects) con una integración Matter de fabricante `0xFFF1` y
producto `0x8001`.

El código está en [`firmware/examples`](../firmware/examples) y [`probes/matter`](../probes/matter). El que
apaga y enciende BLE (sección 2) está en el commit `a69b1a6`.
