# UBOS 部署检查清单（单节点，production 模式）

配套脚本：`crates/ubos-node/packaging/install-ubos.sh`；试用工具：`verify/acceptance/trial/`。详细原理见 `crates/ubos-node/packaging/INSTALL.md`；首次试用的记录和发现（T-1 到 T-6）见 `docs/reports/trial-deploy-zh.md`。

---

## 一、部署前（准备，约 30 分钟，大多是一次性的）

- [ ] **服务器**：专用机器，不和其他网站共用；4 核 / 8 GB / 50 GB SSD；Ubuntu 24.04；x86-64。
- [ ] **备份盘**：另挂一块盘或网络存储（例如挂载到 `/var/backups/ubos`）。只有一块盘时，主机坏了备份也就没了。
- [ ] **域名**：添加一条 A 记录指向服务器 IP。如果用 Cloudflare，要设为**仅 DNS（灰色云朵）**。
- [ ] **端口**：云防火墙或安全组放行 **443**（用 certbot 时还要放行 **80**）和 22。注意：本机测试能通，不代表外网能通。
- [ ] **证书**：二选一。
  - 让脚本用 certbot 自动申请（需要一个邮箱地址，80 端口要空闲并能从外网访问）；
  - 用你自己的证书文件：`fullchain.pem` 和 `privkey.pem`。
- [ ] **安装包**：`ubos-server-<版本>-x86_64-linux.tar.gz` 和 `SHA256SUMS`。在构建机或 CI 上用 `build.sh --web --buks` 生成，再从 GitHub Release 下载或用 scp 拷到服务器。**服务器上不需要编译。**
- [ ] **密码管理器**：提前准备好，用来保存 admin 密码和第二管理员 checker 的密码。

## 二、部署中（约 10 分钟）

```bash
# 1) 只检查，不改动任何东西：所有“不行”的项都要先解决
sudo crates/ubos-node/packaging/install-ubos.sh --check-only --domain ubos.example.com

# 2) 安装
sudo crates/ubos-node/packaging/install-ubos.sh --package ubos-server-<版本>-x86_64-linux.tar.gz --sums SHA256SUMS \
     --domain ubos.example.com --certbot you@example.com
```

- [ ] 运行到最后，脚本会要求设置 admin 密码。**先把输入法切到英文（ABC）**，再输入。中文输入法会把 `$ ( !` 之类的符号打成全角，之后浏览器里就登录不上了。
- [ ] 全程不要把密码、密钥或邀请链接贴到聊天、工单或文档里。

## 三、部署后（约 15 分钟）

- [ ] **从外网**（比如你自己的电脑或手机）打开 `https://<域名>/app/`，用 admin 登录。
- [ ] **安装验证**：`python3 verify/acceptance/ph3/run_host.py --out ~/ubos-trial/reports verify-install`，应该全部通过。注意这一步会故意杀掉进程一次，大约 10 秒不可用。
- [ ] **离线保存两把密钥**：`/etc/ubos/root.key`、`/etc/ubos/backup.key`。丢了它们，备份读不出来，数据也解不开。
- [ ] **安装业务包**：`sudo python3 verify/acceptance/trial/trial_setup.py --url https://<域名>`（演示用；正式使用按 INSTALL.md §8，由两位管理员审批）。
- [ ] **设置第二管理员 checker 的密码并保存好**：它是双人审批必需的，也是 admin 密码丢失时唯一的补救途径。
- [ ] **定时器**：`systemctl list-timers 'ubos*'` 里能看到每日备份和每月演练。
- [ ] **一周后复查**：`du -sh /var/backups/ubos`、`df -h`，确认备份没有把盘写满。备份盘小的话，调低 `archive_timeout` 或 `retention_days`。

## 四、日常（每周 5 分钟）

- [ ] `systemctl --failed` 没有 ubos 相关的单元；`curl -s https://<域名>/readyz` 返回 `ready`。
- [ ] 每月 1 日的恢复演练成功：`ls /var/backups/ubos/reports/` 里有新的 `drill-*.json`。
- [ ] 证书剩余有效期大于 14 天：`openssl x509 -in /etc/ubos/tls/fullchain.pem -noout -enddate`。

## 五、升级（每次约 5 分钟）

- [ ] 拿到新版本的安装包，先校验 SHA256，再解压。
- [ ] 执行 `ubos-server upgrade --config /etc/ubos/ubos.toml --binary ./ubos-server-<新>/bin/ubos-server --service ubos-server`，然后替换 `web/`。
- [ ] 退出码为 0，报告里 `"ok": true`；失败的话，按运维说明第 6.3 节回退。

---

### 常见坑（都实际遇到过）

| 现象 | 原因 | 处理 |
|---|---|---|
| 浏览器一直转圈 | 云防火墙没放行端口（T-5） | 在云控制台放行，或者改用 443 |
| 密码在终端里正确，浏览器里不对 | 终端里开着中文输入法，打出了全角符号（T-3） | 切到英文后用 `verify/acceptance/trial/reset_password.py` 重设 |
| 忘了 admin 密码 | `--new-invitation` 只在没有任何活动管理员时才有效（T-2） | 用 checker 登录后给 admin 重设；两个都忘了只能清空重建 |
| 重启后原有网站打不开 | 另一个服务（如 nginx）先占了 80/443（T-6） | 关掉不需要的服务的开机自启；用专用服务器就不会遇到 |
| 硬盘很快被备份占满 | `archive_timeout = 60` 时每分钟产生 16 MB 的 WAL（T-1） | 用单独的大备份盘，或者调大 `archive_timeout`、调低保留天数 |
| 放在反向代理后面，有人连续输错密码后所有人都登录不了 | 限流按来源计算，所有用户在 UBOS 看来都是代理这一个来源（T-4） | 等 15 分钟；尽量不要放在反向代理后面 |
