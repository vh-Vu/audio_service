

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

## PLAYBACK REQUEST
| Request            | Opcode | Payload                       | Description               |
| ------------------ | :----: | ----------------------------- | ------------------------- |
| GET_PLAYBACKS      |  0x21  | None                          |     |
| SET_PLAYBACK_MUTE  |  0x22  | `u32 playback_id`             |     |
| SET_PLAYBACK_UNMUTE|  0x23  | `u32 playback_id`             |     |
| SET_PLAYBACK_VOLUME|  0x24  | `u32 playback_id`, `f32 volume` |     |
| MOVE_PLAYBACK      |  0x25  | `u32 playback_id`, `u32 output_id` |     |

## VU SUBSCRIBE
| Request            | Opcode | Payload                       | Description               |
| ------------------ | :----: | ----------------------------- | ------------------------- |
| SUBSCRIBE_VU       |  0x81  | None                          |     |
| UNSUBSCRIBE_VU     |  0x82  | None                          |     |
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
| LIST_PLAYBACKS     | 0x31   | `Vec<PlaybackStreamInfo>`|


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

## PLAYBACK EVENT
| Event                  | Opcode | Payload                 |
| ---------------------- | ------ | ----------------------- |
| PLAYBACK_UPDATED       | 0x32   | `PlaybackStreamInfo`    |
| PLAYBACK_REMOVED       | 0x33   | `u32 playback_id`       |
| PLAYBACK_ADDED         | 0x34   | `PlaybackStreamInfo`    |

## VU EVENT
| Event                  | Opcode | Payload                 |
| ---------------------- | ------ | ----------------------- |
| STREAM_VU_UPDATED      | 0x83   | `u8 type stream, u32 output_id, f32 vu_meter`    |

# Structer
## DeviceInfo

| Field       | Type   | Description |
| ----------- | ------ | ----------- |
| index       | u32    | |
| volume      | f32    | 0.00 ~ 1.00 |
| mute        | bool   | |
| name_length | u16    | Length of the name field|
| name        | String | Name device (not real name) that human can read|

## PlaybackStreamInfo


| Field       | Type   | Description |
| ----------- | ------ | ----------- |
| index       | u32    | |
| volume      | f32    | 0.00 ~ 1.00 |
| mute        | bool   | |
| name_length | u16    | Length of the name field|
| name        | String | Name playback|
| app_name_length| u16 | Length of the app_name field|
| app_name    | String | Name app (client)|
| device_index       | u32    | |
