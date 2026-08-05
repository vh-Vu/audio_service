

- Unix Domain Socket (SOCK_STREAM)
# SOCKET
UDS path:

```/tmp/simple_audio_service.sock```
Using base64 for communication
Endpacket with '\n'
# Name - Field - Description


| Field            | Size    | Description                         | 
| ---------------- | ------- | ----------------------------------- | 
| Opcode           | 1 Byte  | Type of (Request, Respone, Event)   |
| Client Request ID| 8 Bytes | Client generated request identifier |
| Payload          | Dynamic | Depend on request                   |


## Header Response



## Header Event



# REQUEST

## Header
| Opcode  | Client Request ID | Payload |
| ------- | ----------------- | ------- |
| 1 Byte  | 8 Bytes           | Dynamic | 

## OUTPUT REQUEST


| Request            | Opcode | Payload                       | Description               |
| ------------------ | :----: | ----------------------------- | ------------------------- |
| GET_OUTPUTS        |  0x01  | None                          | Get all output devices    |
| GET_DEFAULT_OUTPUT |  0x02  | None                          |                           |
| SET_OUTPUT_MUTE    |  0x03  | `u32 output_id`               | Mute output device        |
| SET_OUTPUT_UNMUTE  |  0x04  | `u32 output_id`               | Unmute output device      |
| SET_DEFAULT_OUTPUT |  0x05  | `u32 output_id`               | Set default output device |
| SET_OUTPUT_VOLUME  |  0x06  | `u32 output_id`, `f32 volume` | Set output volume         |
# RESPONSE
## Header
| Opcode  | Client Request ID | Payload |
| ------- | ----------------- | ------- |
| 1 Byte  | 8 Bytes           | Dynamic | 

| Response           | Opcode | Payload           |
| ------------------ | :----: | ----------------- |
| OK                 | 0xF0   | NONE              |
| LIST_OUTPUTS       | 0x11   | `Vec<DeviceInfo>` |
| DEFAULT_OUTPUT     | 0x12   | `u32 output_id`   |
| ERROR              | 0xFF   | `String`          |


# Event
## Header
| Opcode  | Payload |
| ------- | ------- |
| 1 Byte  | Dynamic | 

## OUTPUT EVENT
| Event                  | Opcode | Payload         |
| ---------------------- | ------ | --------------- |
| OUTPUT_UPDATED         | 0x13   | `DeviceInfo`    |
| OUTPUT_REMOVED         | 0x14   | `u32 output_id` |
| OUTPUT_ADDED           | 0x15   | `DeviceInfo`    |
| OUTPUT_DEFAULT_CHANGED | 0x16   | `u32 output_id` |

# Structer
## DeviceInfo

| Feild       | Type   | Description |
| ----------- | ------ | ----------- |
| index       | u32    | |
| volume      | f32    | 0.00 ~ 1.00 |
| mute        | bool   | |
| name_length | u16    | Length of the name field|
| name        | String | Name device (not real name) that human can read|
