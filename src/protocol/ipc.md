

- Unix Domain Socket (SOCK_STREAM)
# SOCKET
UDS path:

```/tmp/simple_audio_service.sock```
# HEADER

## Header Request


This is a structure for a request

| Opcode  | Client Request ID | Payload |
| ------- | ----------------- | ------- |
| 1 Byte  | 8 Bytes           | Dynamic | 

---

| Field            | Size    | Description                         | 
| ---------------- | ------- | ----------------------------------- | 
| Opcode           | 1 Byte  | Request type                        |
| Client Request ID| 8 Bytes | Client generated request identifier |
| Payload          | Dynamic | Depend on request                   |               

# REQUEST

## OUTPUT REQUEST
| Request            | Opcode | Payload                       | Description               |
| ------------------ | :----: | ----------------------------- | ------------------------- |
| GET_OUTPUTS        |  0x01  | None                          | Get all output devices    |
| SET_OUTPUT_MUTE    |  0x02  | `u32 output_id`               | Mute output device        |
| SET_OUTPUT_UNMUTE  |  0x03  | `u32 output_id`               | Unmute output device      |
| SET_DEFAULT_OUTPUT |  0x04  | `u32 output_id`               | Set default output device |
| SET_OUTPUT_VOLUME  |  0x05  | `u32 output_id`, `f32 volume` | Set output volume         |

# RESPONSE

| Response           | Opcode | Payload           |
| ------------------ | :----: | ----------------- |
| OK                 | 0xF0   | NONE              |
| LIST_OUTPUTS       | 0x10   | `Vec<DeviceInfo>` |
| ERROR              | 0xFF   | `String`          |


# Event
## OUTPUT EVENT
| Event                  | Opcode | Payload         |
| ---------------------- | ------ | --------------- |
| OUTPUT_UPDATED         | 0x11   | `DeviceInfo`    |
| OUTPUT_REMOVED         | 0x12   | `u32 output_id` |
| OUTPUT_ADDED           | 0x13   | `DeviceInfo`    |
| OUTPUT_DEFAULT_CHANGED | 0x14   | `u32 output_id` |
# Structer
## DeviceInfo

| Feild       | Type   | Description |
| ----------- | ------ | ----------- |
| index       | u32    | |
| volume      | f32    | 0.00 ~ 1.00 |
| mute        | bool   | |
| default     | bool   | |
| name_length | u64    | Length of the name field|
| name        | String | Name device (not real name) that human can read|
