# 安装计时表（NR-OPER-001：按指南 30 分钟内装好）

- 安装人：____________（**不是**安装指南的作者：□ 确认）　　见证人：____________
- 主机：____________　　日期：____________　　发布包版本：____________
- 指南：`crates/ubos-node/packaging/INSTALL.md` 第 2–7 节。只按指南做；指南没写清楚、需要问人的地方，记在“卡住的地方”。
- **第 8 节（安装 `leave` 2.0）这次不做**：验收要先装 1.1 再升级到 2.0（SCN-608），由管理员清单第 2–4 节完成。第 9 节（监控）在计时之外做。
- 计时范围：从开始第 2 节，到第 7 节检查通过（经 TLS 的 `/readyz` 返回 `ready`）为止。
- **不计时**的准备工作（事先完成，第 1 节）：主机和操作系统、PostgreSQL 16 的软件包、域名解析、TLS 证书的签发、发布包拷到主机、`check_host.py --stage before-install` 通过。

开始时间：____:____

| 指南章节 | 内容 | 完成时间 | 卡住的地方 / 备注 |
|---|---|---|---|
| 2 | 安装程序（Install the binary） | ____:____ | |
| 3 | 准备 PostgreSQL（Prepare PostgreSQL） | ____:____ | |
| 4 | 密钥、证书和配置（配置里 `production`，VAE 为 `acme`） | ____:____ | |
| 5 | 初始化第一个租户和管理员（Bootstrap） | ____:____ | |
| 6 | 启动服务和备份（Start the service and the backups） | ____:____ | |
| 7 | 检查安装（Check the installation） | ____:____ | |

结束时间：____:____　　**总用时：______ 分钟**（要求 ≤ 30）　　□ 达到　□ 未达到

装完后立即运行（不计时）：

```
sudo python3 verify/acceptance/ph3/check_host.py --stage after-install --key ~/ubos-acceptance/runner.key
sudo python3 verify/acceptance/ph3/run_host.py --key ~/ubos-acceptance/runner.key verify-install
```

- [ ] 两条命令都是 `PASS`。

指南里需要修改的地方（写给文档作者）：

1. ________________________________________________
2. ________________________________________________

安装人签名：____________　　见证人签名：____________
