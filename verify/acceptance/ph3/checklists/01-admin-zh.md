# 管理员清单（8b 主机、8c 首次设置与 SCN-608、8d 验收实例）

管理员：____________　　主机：____________　　域名：____________

约定：`K=~/ubos-acceptance/runner.key`，`U=https://<域名>`，当前目录是代码仓库的根目录。
每条命令结束时打印 `PASS` 或 `FAIL` 和报告文件名。`FAIL` 时不要继续，先看报告里 `ok: false` 的那一项。

## 0. 准备（D1 之前）

- [ ] 主机满足 DEC-131 第 6 项：Linux x86-64（建议 Ubuntu 24.04 LTS），≥4 核，≥8 GB 内存，≥50 GB 可用磁盘，PostgreSQL 16，systemd，NTP 对时。
- [ ] 域名已解析到主机；TLS 证书已签发（内部 CA 时：每台验收用的电脑已信任该 CA，并在验收记录里写明）。
- [ ] 主机上有：发布包 `ubos-server-<版本>-x86_64-linux.tar.gz`、代码仓库（发布版本对应的提交）、`buks/leave/dist/`（把发布包里的 `buks/` 拷进代码仓库，再 `touch buks/leave/dist/*`；见 INSTALL.md 第 2 节）。
- [ ] 已安装 Prometheus 和 Alertmanager。
- [ ] 已建状态目录和运行密钥：

  ```
  install -d -m 700 ~/ubos-acceptance
  (umask 077; openssl rand -hex 32 > ~/ubos-acceptance/runner.key)
  cp verify/acceptance/ph3/people.example.json ~/ubos-acceptance/people.json
  ```

- [ ] 已编辑 `~/ubos-acceptance/people.json`：四个人的姓名、用户名、角色（`employee`、`manager`、`head`、`hr` 各一人），`holidays` 里填验收期间和休假日期范围内的法定节假日（`"2027-02-11"` 这种格式）。
- [ ] 已用 `python3 verify/acceptance/ph3/kit.py dates <D1> ~/ubos-acceptance/people.json` 生成日期表，填入 `00-overview-zh.md` 第 4 节并发给每个人。命令没有打印 `WARNING`。

## 1. 主机与安装（8b，D1 上午）

- [ ] 1.1 安装前主机检查：`PASS`。

  ```
  python3 verify/acceptance/ph3/check_host.py --stage before-install --key $K \
      --binary ./ubos-server-<版本>-x86_64-linux/bin/ubos-server --web ./ubos-server-<版本>-x86_64-linux/web
  ```

- [ ] 1.2 **限时安装**：由一位**没有写过安装指南**的人按 `crates/ubos-node/packaging/INSTALL.md` 第 2–7 节手工安装，同时填写 `06-install-timing-zh.md`。**不做第 8 节**（那一节直接装 `leave` 2.0；验收要先装 1.1，见下面第 2 节）。配置里 VAE 必须叫 `acme`。用时：____ 分钟（要求 ≤30）。
- [ ] 1.3 安装后主机检查：`PASS`。

  ```
  sudo python3 verify/acceptance/ph3/check_host.py --stage after-install --key $K
  ```

- [ ] 1.4 部署检查：`PASS`（会杀掉一次进程，验证 systemd 自动拉起，约 10 秒不可用）。

  ```
  sudo python3 verify/acceptance/ph3/run_host.py --key $K verify-install
  ```

- [ ] 1.5 监控告警（先按 INSTALL.md 第 9 节装好规则）：`PASS`（会停服务约 3 分钟，直到 `UbosNodeDown` 告警触发并到达 Alertmanager，然后恢复）。

  ```
  sudo python3 verify/acceptance/ph3/run_host.py --key $K monitoring --alertmanager http://127.0.0.1:9093
  ```

- [ ] 1.6 外部 TLS 扫描：在**另一台机器**上运行 `testssl.sh --jsonfile scan.json https://<域名>`（或保存 SSL Labs 的 JSON 报告），把文件拷到主机后导入：`PASS`。

  ```
  python3 verify/acceptance/ph3/run_host.py --key $K tls-scan-import scan.json --host <域名> --scanned-from <机器名>
  ```

## 2. 生产部署的首次设置（8c，D1 下午）

```
A="python3 verify/acceptance/ph3/admin_setup.py --url $U --key $K"
```

- [ ] 2.1 注册人员和第二管理员：`$A people --people ~/ubos-acceptance/people.json`。
  每人一个账号：员工、经理、部门负责人的角色是 `leave.employee`，HR 的角色是 `leave.hr`。
- [ ] 2.2 把 `~/ubos-acceptance/credentials.txt` 里**每个人自己的那一行**单独交给本人（不要群发整份文件）。
- [ ] 2.3 安装 `leave` 1.1：`$A install`。看到“the change set is approved by the second administrator”和“leave 1.1.0 is installed”。
- [ ] 2.4 建组织：`$A organisation`（一个部门、四条员工记录、今年和明年两个休假年度、节假日）。
- [ ] 2.5 HR 开账：`$A hr-opening`。最后一行的余额是每人 `annual 15`、`sick 10`。
  （这一步以 HR 的账号执行；请 HR 本人在场。HR 已改密码时加 `--ask-hr-password`，由 HR 自己输入。）

说明：1.1 版没有给普通人员的读取策略（2.0 才有，DEC-123），所以 1.1 下员工和 HR 登录网页后导航里只有 **Inbox**，页面写 “Nothing waits for you.”，没有请假系统的任何页面。这是预期现象，不是故障。因此 1.1 下的申请在管理员的终端上、由**本人输入自己的密码**通过接口提交。

## 3. 1.1 下的申请（SCN-608 的前提）

```
L="python3 verify/acceptance/ph3/leave_1x.py --url $U"
```

- [ ] 3.1 员工 A1 本人输入密码，提交 P1（2 天）：
  `$L request --username <A1 用户名> --type annual --first <P1 第一天> --last <P1 最后一天> --reason vacation`
  → 打印 `STORED: request a1-1 … 2 days, pending with <经理姓名>`。
- [ ] 3.2 经理 A2 本人输入密码，批准 P1：`$L approve --username <A2 用户名> --request a1-1` → `DONE`。
- [ ] 3.3 员工 A1 提交 P2（1 天），**不审批**：
  `$L request --username <A1 用户名> --type annual --first <P2 日期> --last <P2 日期> --reason family`
  → `STORED: request a1-2 … pending`。记下打印的到期日（due on）：__________
- [ ] 3.4 `$L list`：a1-1 为 `approved`，a1-2 为 `pending`。
- [ ] 3.5 恢复演练（此时库里已有真人数据）：`sudo python3 verify/acceptance/ph3/run_host.py --key $K drill` → `PASS`。

## 4. 升级到 2.0（SCN-608）

- [ ] 4.1 **先**注册定时任务用的服务主体（DEC-128 第 1 项）：`$A service-principal`。
- [ ] 4.2 升级：`$A upgrade`。必须看到：
  - [ ] “the upgrade rewrote nothing: the 2 stored requests and the … ledger accounts are byte-identical before and after it”
  - [ ] “the port migrate takes the 1 pending requests over (a1-2)”
  - [ ] “all 8 balances are equal before and after the upgrade”
  - [ ] 最后 `PASS`，报告在 `verify/reports/ph3-8/people/scn-608-upgrade-<时间>.json`
- [ ] 4.2a 安全验证 VER-SEC-2950（EXIT-3-18，DEC-132 第 3 项）——**在经理批准 P2 之前**做（需要一条待审批的申请）：
  `sudo python3 verify/acceptance/ph3/run_host.py --key $K security --request a1-2`
  - [ ] “MET-SEC-021: 0 requests succeed beyond the grants of the policy set”
  - [ ] “every request the policy set permits is admitted”
  - [ ] “the run wrote no business record”（申请和台账在运行前后逐字节相同）
  - [ ] “the 4 probe principals are deprovisioned”（脚本临时注册的 4 个探测账号 `sec-2950-…` 已注销）
  - [ ] “the run leaves no pending change behind”（脚本撤回了自己留下的审批请求；运行前后等待审批的条目相同）
  - [ ] 最后 `PASS`；报告在 `verify/reports/ph3-8/security/sec-2950-<时间>.json` 和同名 `.md`。
  约 2 分钟，不停服务，不改业务数据。`.md` 末尾“Findings outside the pass criterion”如有内容，抄入验收记录第 4 节。
  **演练缺陷 K-1 已修复（DEC-135）：** 运行中脚本以管理员身份调用审批步骤的 `grant`，内核会把它存成等待经理审批的请求；脚本在结束前把自己留下的这些请求撤回，并核对运行前后等待审批的条目完全相同（上面最后一项检查）。所以运行之后经理的 **Inbox** 里 P2 仍然只有一条（**WAITING FOR YOUR APPROVAL (1)**），`$A status` 的 `pending_changes` 仍是 1。不是这样的话，写入验收记录第 4 节。
- [ ] 4.3 通知大家：现在可以在浏览器里登录了（`$U/app/`）。员工先做 `02-employee-zh.md` 的第 1 节（核对升级前的申请）。
- [ ] 4.4 节点原地升级（库里有真人数据和 2.0 的业务包；约 1 分钟不可用，先通知大家）：
  `sudo python3 verify/acceptance/ph3/run_host.py --key $K upgrade [--binary <新版本的二进制>]` → `PASS`。
  没有更新的版本时不带 `--binary`，报告里会写明 `same_build`（同一版本重新走了一遍升级流程）。
- [ ] 4.5 `$A status`：`buk` 一栏是 `"status": "installed", "version": "2.0.0"`，`people` 里四个人都在。`pending_changes` 是此刻等待审批的条目数：经理批准 P2 之前是 1（做没做过 4.2a 都是 1），批准 P2 之后、还没有新申请时是 0。

## 5. 见证日常流程（D1、D2、D4）

- [ ] 5.1 D1：SCN-601、602、603、604 完成，四份清单对应的步骤都打了勾。
- [ ] 5.2 D1：员工已提交 Q7（SCN-605）。提醒经理：**D4 之前不要处理 Q7**。
- [ ] 5.3 D2：SCN-606 完成。
- [ ] 5.4 D4 08:00 以后：SCN-605 完成；A1 年假余额 5，A2 年假余额 12。
- [ ] 5.4a 部门负责人（A3）由管理员兼任时：用**另一个浏览器**和 A3 的账号登录，不在管理员的窗口里操作（DEC-132 第 5 项）。
- [ ] 5.5 核对多角色情况：兼任的人是否用了不同的浏览器和账号；写入验收记录。

## 6. 验收实例（8d，D2）

用一个能执行 `sudo -u postgres psql` 的运维账号（不是 root），先 `sudo -v`。

```
D="python3 verify/acceptance/ph3/run_demo.py --key $K"
```

- [ ] 6.1 全年演示：`$D demo` → “97 of 97 checks”，三张表与预期结果一致，`PASS`（约 5–15 分钟；结束时自动删库）。
- [ ] 6.2 启动给人用的验收实例：`$D browser-start`。把打印出的 SSH 隧道命令和 HR 账号交给 HR（A4）。
  （打印 “a source file of the Buk is newer than an archive” 时：`buks/leave/dist/` 的文件时间早于检出的源文件；归档确实是这个提交构建的，就运行 `touch buks/leave/dist/*` 后重试。）
- [ ] 6.3 HR 按 `05-hr-zh.md` 第 2 节在浏览器里做“发放”（Grant）。
- [ ] 6.4 HR 说“请拨时钟”时：`$D clock 2027-12-31T23:55:00.000000Z`。
- [ ] 6.5 HR 在浏览器里做“结转”（Close）并核对余额之后：`$D browser-stop` → `PASS`（读取证据、写签名报告、停实例、删库）。
- [ ] 6.6 `pgrep -af ubos-server` 只剩生产的那个进程；`sudo -u postgres psql -Atc "select datname from pg_database"` 里没有 `ubos_accept_*`。否则运行 `$D teardown`。

## 7. 收尾

- [ ] 7.1 `python3 verify/acceptance/ph3/kit.py check verify/reports/ph3-8/host/*.json verify/reports/ph3-8/people/*.json verify/reports/ph3-8/demo/*.json verify/reports/ph3-8/security/*.json`：每个报告 `signature valid`，没有 `dry run` 标记。报告引用的原始文件（`restore-drill-report-*`、`upgrade-report-*`、`leave-demo-*` 等）打印 “not a report of the kit (an evidence file named by one)”，这是正常的。
- [ ] 7.2 把签过字的清单扫描成 PDF 放进 `verify/reports/ph3-8/people/`。
- [ ] 7.3 填写并签署 `verify/reports/ph3-8/acceptance-record.md`。
- [ ] 7.4 提交 `verify/reports/ph3-8/`。**运行密钥、`~/ubos-acceptance/` 和所有密码留在主机上，不进仓库。**

## 偏差记录

| 步骤 | 时间 | 看到了什么 | 怎么处理的 |
|---|---|---|---|
| | | | |
| | | | |

管理员签名：____________　　日期：____________
