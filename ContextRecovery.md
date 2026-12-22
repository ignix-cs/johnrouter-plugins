# GPT 上下文恢复

当一个 GPT 渠道拒绝另一个渠道生成的加密推理记录，返回 `invalid_encrypted_content` 时，只要客户端仍发送可见历史，就可以用这个插件继续工作。插件在 JohnRouter 选站前重建 `input`，保留消息顺序、公开摘要和工具结果。插件没有上游密钥，不发起模型请求，不记录或缓存会话。

## 安装

Linux x86-64 可直接使用 [v1.1.0 静态可执行文件](https://github.com/ignix-cs/johnrouter-plugins/releases/download/v1.1.0/context-recovery-x86_64-unknown-linux-musl)。核对[固定版本目录](https://github.com/ignix-cs/johnrouter-plugins/blob/v1.1.0/index.json)中 `context-recovery` 的 SHA-256，再以专用账户运行。无需 Rust 或 Node.js 运行环境。

```sh
sha256sum context-recovery-x86_64-unknown-linux-musl
chmod 700 context-recovery-x86_64-unknown-linux-musl
# 通过密钥管理工具注入 PLUGIN_TOKEN
./context-recovery-x86_64-unknown-linux-musl
```

其他平台可在源码根目录运行 `cargo build --release --locked`，程序位于 `target/release/context-recovery`。服务默认监听 `127.0.0.1:8789`，可通过 `LISTEN_ADDR` 设置地址和端口。跨主机时请使用受保护的 TLS 连接并限制网络访问。两个接口均要求 Bearer 鉴权。

## 接入 JohnRouter

1. 插件源填写 `https://github.com/ignix-cs/johnrouter-plugins`，发现「GPT 上下文恢复」后选择「接入已部署服务」。
2. 同机部署时填写 `http://127.0.0.1:8789` 和服务的 `PLUGIN_TOKEN`，只授权 `before_request`，超时可设为 2000 毫秒。
3. 插件配置填写 `{"client_keys":["handoff"]}`。将 `handoff` 换成需要跨渠道续话的客户端密钥**名称**，不要填写密钥值。可列出多个名称。
4. 用对应的客户端密钥重新发送含可见历史的请求。目标模型由客户端和现有路由决定。已执行过的工具应提供原调用和结果，避免重复操作。

也可直接加入网关配置，替换示例中的服务密钥和客户端名称。

```toml
[plugins.context-recovery]
url = "http://127.0.0.1:8789"
token = "<PLUGIN_TOKEN>"
hooks = ["before_request"]
timeout_ms = 2000
on_error = "fail_closed"
config = { client_keys = ["handoff"] }
```

**权限与故障范围**。网关会向已授权的 `before_request` 服务发送所有适用请求的请求头和正文。名单仅限制改写范围。启用 `fail_closed` 后，服务中断或配置错误会影响经过该钩子的所有请求。停用插件即可撤回改写。

## 哪些历史能继续使用

| 请求内容 | 处理方式 |
| --- | --- |
| `POST /v1/responses` 或 `POST /v1/responses/compact` 的输入数组包含加密 `reasoning` | 在发送前移除该推理项，将非空的 `summary_text` 作为带标记的助手摘要放回原位置。保留其他可见消息、图片、工具调用及结果。移除消息、函数和自定义工具的旧条目 `id`，保留配对用的 `call_id`。 |
| 输入含 `compaction`、`item_reference`、其他加密类型，或请求依赖 `previous_response_id`、`conversation` | 整个请求原样交给网关。仅凭服务端引用或加密压缩块无法还原原文。请用原账号继续，或将本地保留的对话或摘要作为新会话的可见输入。 |
| 恢复后没有可用条目，或加密推理字段格式错误 | 返回脱敏的 400 和 `invalid_encrypted_content`。 |
| 改写后的钩子响应超过 JohnRouter v1 的 2 MiB 限制 | 返回 413。请先缩短历史或提供摘要。插件接收钩子请求的上限是 128 MiB。 |
| 未列入名单、普通明文请求或其他接口 | 原样放行。 |

插件对名单内符合条件的请求主动生效，包括原账号本可正常验证的请求。建议单设跨渠道密钥，原账号日常续话继续使用原密钥。隐藏推理和服务端资源无法迁移，目标渠道仍需支持对应的模型、工具和输入格式。插件保留 `stream`、模型参数和原有路由重试限制，不在收到错误后自动重试。
