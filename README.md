# JohnRouter 官方插件源

在 JohnRouter 的插件页添加以下地址，点击「发现插件」。

```text
https://github.com/ignix-cs/johnrouter-plugins
```

网关读取根目录的 [index.json](index.json) 获取插件清单、权限、版本、下载地址和 SHA-256。需要固定目录版本时可使用[带标签的清单](https://raw.githubusercontent.com/ignix-cs/johnrouter-plugins/v1.1.1/index.json)。

## 插件与部署文档

| 插件 | 独立仓库 | 运行环境 | 接入方式 |
| --- | --- | --- | --- |
| GPT 上下文恢复 | [context-recovery-johnrouter-plugin](https://github.com/ignix-cs/context-recovery-johnrouter-plugin) | Rust 静态可执行文件 | `before_request` |
| Webhook 通知 | [event-webhook-johnrouter-plugin](https://github.com/ignix-cs/event-webhook-johnrouter-plugin) | Node.js 24.2+ | `on_event` |
| OAuth 适配器 | [oauth-adapter-johnrouter-plugin](https://github.com/ignix-cs/oauth-adapter-johnrouter-plugin) | Node.js 24.2+ | Bearer 上游 |

1. 选择插件，核对维护者、权限和版本。从对应仓库下载发布物，用 `sha256sum` 比对目录摘要。
2. 按独立仓库的说明部署服务。每个服务使用独立的 `PLUGIN_TOKEN`，跨主机连接使用 TLS 并限制访问。
3. 在插件页选择「接入已部署服务」，填写服务地址、密钥和配置，按需授权。网关通过 `GET /manifest` 核对插件声明。升级前重新核对权限和摘要。

## 维护约定

每个插件使用独立的 `<功能名>-johnrouter-plugin` 仓库维护源码、测试、部署文档和版本发布。先发布插件，再将对应版本的清单、固定下载地址和 SHA-256 登记到本仓库的 `index.json`。插件版本和目录版本分别管理。

从目录 `v1.1.1` 起，三个插件都由各自的仓库提供下载。原目录 `v1.0.0` 和 `v1.1.0` 的标签和下载链接保留，已有部署无需迁移。
