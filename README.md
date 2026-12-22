# JohnRouter 外部服务

仓库提供 API v1 插件目录 `index.json`。每个插件独立部署。

| 插件 | 运行环境 | 接入方式 |
| --- | --- | --- |
| [GPT 上下文恢复](ContextRecovery.md) | Rust 静态可执行文件 | `before_request` |
| [Webhook 通知](#webhook-通知) | Node.js 24.2+ | `on_event` |
| [OAuth 适配器](OAuth.md) | Node.js 24.2+ | Bearer 上游 |

## 选用与升级

1. 在网关插件页添加 `https://github.com/ignix-cs/johnrouter-plugins` 或指向公开 `index.json` 的 HTTPS 地址，点击「发现插件」。
2. 查阅插件权限，独立核对维护者和发布版本。下载对应版本的发布物，用 `sha256sum` 比对目录摘要。目录和文件来自同一发布者，摘要不能替代来源审核。
3. 使用专用账户单独启动所选服务。用密钥管理工具注入凭据，每个服务使用不同的 `PLUGIN_TOKEN`。默认只在本机监听，跨主机访问应使用 TLS 和网络访问限制。
4. 在插件页选择「接入已部署服务」，填写网关可访问的地址和服务密钥，按需授权。网关通过 `GET /manifest` 检查声明。升级时先检查新权限与摘要，再替换服务并更新登记。

## GPT 上下文恢复

切换 GPT 渠道或模型时，如果客户端仍携带可见的 Responses 历史，可用这个插件处理 `invalid_encrypted_content`。详见[安装、启用范围与恢复限制](ContextRecovery.md)。运行 `cargo test --locked` 检查 Rust 插件。

## Webhook 通知

设置 `PLUGIN_TOKEN` 和 `WEBHOOK_URL`，执行 `node webhook.mjs`。服务默认监听 `127.0.0.1:8787`，可通过 `LISTEN_HOST` 指定监听地址。登记后授权 `on_event`，将超时设为 5000 毫秒。

服务对事件接收端发出 JSON POST，包含 `source`、`kind`、`target`、`message`、`timestamp_ms`、`text`、`content`。投递超时为 4 秒，不跟随重定向。目标返回非 2xx 或网络失败时向网关返回 502。只向可信接收端发送事件。

## OAuth 适配器

详见 [OAuth.md](OAuth.md)。单个进程处理一个已授权账号的标准令牌刷新。将适配器作为 Bearer 上游加入路由，无需授予事件或请求钩子。

运行 `node --test` 检查 Webhook 和 OAuth 的目录记录、文件摘要和模拟服务。
