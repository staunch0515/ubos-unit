# 管理员清单（PH-4 第 5 步：升级、安装 `rooms`、人员与会议室、回归、收尾）

管理员：____________　　主机：____________　　域名：____________

约定：`K=~/ubos-acceptance/runner.key`，`U=https://<域名>`，当前目录是代码仓库（PH-4 发布版对应的提交）的根目录。

```
R="python3 verify/acceptance/ph4/admin_rooms.py --url $U --key $K"
H="sudo python3 verify/acceptance/ph4/run_upgrade.py --key $K"
```

每条命令结束时打印 `PASS` 或 `FAIL` 和报告文件名。`FAIL` 时不要继续，先看报告里 `ok: false` 的那一项。

## 0. 准备（D1 之前）

- [ ] 0.1 PH-3 已验收；主机保持 PH-3 验收结束时的样子（PH-3 验收版本的节点、`leave` 2.0、真人数据）；`~/ubos-acceptance/` 里有 `state.json`、`runner.key`、`people.json`。
- [ ] 0.2 主机上有：PH-4 发布包 `ubos-server-<版本>-linux-x86_64.tar.gz`（已解压，含 `bin/ubos-server` 和 `web/`）；代码仓库检出到发布版本的提交；`buks/leave/dist/`（含 `leave-2.0.0.*` **和** `leave-2.1.0.*`）和 `buks/rooms/dist/`（用 `rsync -a` 拷贝）。
- [ ] 0.3 `cp verify/acceptance/ph4/rooms.example.json ~/ubos-acceptance/rooms.json` 并编辑：
  - R2 的 `username` 填 PH-3 经理（A2）的用户名，R4 填 PH-3 员工（A1）的用户名——**已有账号的人不写 `name`**，只是加角色；
  - R1、R3 是新账号：填 `name` 和新的 `username`；
  - `rooms_administrator` 填 R3 的用户名；Boardroom 的 `manager` 填 R2 的用户名。
- [ ] 0.4 `python3 verify/acceptance/ph4/kit4.py dates <D1> ~/ubos-acceptance/people.json`：没有打印 `WARNING`；把日期抄进 `00-overview-zh.md` 第 4 节，发给每个人。
- [ ] 0.5 通知大家 D1 上午升级，约 1 分钟不可用。

## 1. 升级前（D1 上午）

- [ ] 1.1 请员工 A1 在浏览器里提交请假申请 **L0**（年假 1 天），**经理不要处理**（`06-leave-again-zh.md` 第 1 节）。
- [ ] 1.2 `python3 verify/acceptance/ph3/admin_setup.py --url $U --key $K status`：`"version": "2.0.0"`，`pending_changes` 为 1（L0）。
- [ ] 1.3 基线：`$R baseline` → `PASS`。打印 “leave 2.0.0 holds … objects of its classes, … ledger accounts, … balances, 1 open decisions; the inbox of 4 people is read”。
  （HR 改过初始密码时加 `--ask-hr-password`，由 HR 本人输入；其他人改过密码的，其 Inbox 不参加比较，报告里 `inbox_not_read` 会列出代号——抄入验收记录。）

## 2. 升级到 PH-4 发布版（VER-SCN-4540 第 1 步）

- [ ] 2.1 节点和网页客户端：

  ```
  $H release --binary ./ubos-server-<版本>-linux-x86_64/bin/ubos-server --web ./ubos-server-<版本>-linux-x86_64/web
  ```

  必须看到：
  - [ ] “one command upgrades in place — new version, configuration, base backup, node stopped, restore point, migrations, install, verification, start”
  - [ ] “the release is another build than the installed one”
  - [ ] “the web client of the release is installed at … ; the earlier one is kept as web.previous”
  - [ ] “NOTHING of leave changed across the upgrade of the release: …”
  - [ ] 最后 `PASS`。用时（报告 `timing`）：整步 ____ 秒，升级命令 ____ 秒。
  （打印的 “note what the new build serves differently” 是说明，不是失败：新版本对页面的描述方式有改进。）
- [ ] 2.2 `leave` 2.0 → 2.1：`$R leave-upgrade` → `PASS`。必须看到：
  - [ ] “the upgrade of leave to 2.1.0 is staged with its upgrade verification record; the plan names what changes”
  - [ ] “the change set is approved by the second administrator”
  - [ ] “the upgrade rewrote nothing: the … objects of the classes of leave …, the … ledger accounts, the … balances, the 1 open decisions and every inbox are equal before and after”
  - 用时（报告 `result.seconds`）：____ 秒。
  （**【待 BPA 1.0.1】** `leave` 2.1 在 2e 之后才正式发布；2e 若增加需要迁移的内容，这一步会多一项检查，届时更新本清单。）

## 3. 安装 `rooms`（SCN-707 第 1 步）

- [ ] 3.1 记录头根：`$H point before-rooms` → `PASS`（“the head roots of … branches are recorded”）。
- [ ] 3.2 安装：`$R install` → `PASS`。必须看到：
  - [ ] “its install plan adds 4 classes, the logic and … objects, changes and removes nothing, and names nothing of leave”
  - [ ] “one change set on the protected line — submitted by the administrator, who cannot approve it (IAM.DENIED), approved by the second administrator, merged”
  - [ ] “rooms 1.0.0 is installed with its verification record (… 5 shipped scenarios …)”
  - [ ] “both packages are listed as installed with their versions and verification records”
  - [ ] “NOTHING of leave changed — …”
  - 用时（报告 `result.seconds`）：____ 秒。
- [ ] 3.3 再记录头根并比较：`$H point after-rooms --against before-rooms` → `PASS`。
  （安装的撤销（SCN-707 A1）不在生产上做，证据是第 4 步的模拟主机运行 `verify/reports/ph4-4/`。）

## 4. 人员、角色、会议室（SCN-707 第 2 步）

- [ ] 4.1 `$R people --people ~/ubos-acceptance/rooms.json`。看到 R2、R4 各一行 “… is given rooms.user as well and now holds ['leave.employee', 'rooms.user']”，R1、R3 各一行 “the principal of …”。
- [ ] 4.2 建会议室（以会议室管理员 R3 的账号执行，**请 R3 在场**；这一步在把账号交给 R3 之前做，否则加 `--ask-password` 由 R3 输入密码）：
  `$R rooms` → “… is named the rooms administrator, by that person”，然后 Atlas、Birch、Boardroom 各一行 “the room … is added”。
- [ ] 4.3 把 `~/ubos-acceptance/credentials-rooms.txt` 里 R1、R3 **各自的那一行**单独交给本人。告诉 R2、R4：沿用请假系统的账号，**请重新登录一次**。
- [ ] 4.4 `$R compare` → `PASS`：“across the whole upgrade — the release, leave 2.0.0 → 2.1.0, the installation of rooms, the roles — the data of leave is equal to the baseline …”。
- [ ] 4.5 `$R status`：`leave` 2.1.0 和 `rooms` 1.0.0 都是 `installed`；R2、R4 的 `roles` 各有两项；三间会议室；`pending_changes` 为 1（L0）。
- [ ] 4.6 通知大家：可以开始了（`$U/app/`）。

## 5. 见证（D1 下午 – D4）

- [ ] 5.1 D1：SCN-701、702、703 完成；R1 已提交 B7 和 B9。提醒 R2：**B7（Expiry test）不要处理**。
- [ ] 5.2 D1：请假 L0 已由经理批准；SCN-601 … 604 重做完成；A1 已提交 L7。提醒经理：**D4 之前不要处理 L7**。
- [ ] 5.3 D1 下班前，恢复演练（库里已有两个系统的真人数据）：`$H drill` → `PASS`，最后一项 “the serving node still lists both Buks after the drill”。
- [ ] 5.4 D2：SCN-705 A1（B7 过期）、SCN-704、706、707 完成；请假 SCN-606 完成。
- [ ] 5.5 **【待 BPA 1.0.1】** D2：SCN-705 第 1 步，在管理员终端上、由 R2 **本人输入密码**：

  ```
  python3 verify/acceptance/ph4/decision.py --url $U reject --username <R2 用户名> --title "Review" --comment "Board meeting"
  ```

  → 打印 `DONE: … the booking 'Review' is rejected`。（打印 `NOT FOLLOWED` 说明节点还不是带 BPA 1.0.1 的版本：**停止**，写入偏差。在 BPA 1.0.1 发布之前不要运行这条命令。）
- [ ] 5.6 D4 08:00 以后：请假 SCN-605 完成（部门负责人批准 L7）。
- [ ] 5.7 核对多角色情况：R2 = A2、R4 = A1 各用一个账号、一个浏览器；兼任 R1 或 R3 的人用了不同的浏览器。写入验收记录。

## 6. 验收实例（D2）：SCN-607、全年演示、两个演示同机

用一个能执行 `sudo -u postgres psql` 的运维账号（不是 root），先 `sudo -v`。命令是 PH-3 工具包的（报告里的工具包名称仍写 PH-3），输出放到 PH-4 的目录：

```
D="python3 verify/acceptance/ph3/run_demo.py --key $K --out verify/reports/ph4-5/demo"
```

- [ ] 6.1 `$D demo` → “97 of 97 checks”，`PASS`（PH-4 的程序上跑请假全年演示）。
- [ ] 6.2 `$D browser-start`；HR 按 PH-3 的 `05-hr-zh.md` 第 2 节做 SCN-607；`$D clock 2027-12-31T23:55:00.000000Z`；`$D browser-stop` → `PASS`。
- [ ] 6.3 两个演示在同一台服务器上（请假全年 + 会议室一周，MET-OPS-024）：先建一个临时的库和角色，然后

  ```
  PGPASSWORD=… python3 verify/ops/ph4-4/together.py --binary /usr/local/bin/ubos-server --forge <forge> \
      --database "host=127.0.0.1 user=<角色> dbname=<库>" --report verify/reports/ph4-5/demo/together.json
  ```

  → 请假 97 / 97，会议室 108 / 108，六张表全部一致。结束后删掉临时的库和角色。
- [ ] 6.4 `pgrep -af ubos-server` 只剩生产的那个进程；没有遗留的 `ubos_accept_*` 库。

## 7. 回归与追溯（EXIT-4-11）

在发布版本的提交上运行（构建机或主机；需要数小时）：

- [ ] 7.1 `bash docs/tools/regen_all.sh` → 系统卷和财务需求都是 `errors: 0`，0 警告，Must 缺口 0。
- [ ] 7.2 PH-1 … PH-3 回归：

  ```
  python3 verify/regression/run.py --phases 0,1,2,3 --profile release \
      --database "host=127.0.0.1 user=<角色> dbname=<库>" --out verify/reports/ph4-5/regression
  ```

  → 退出码 0；`report.md` 里没有失败的套件。套件数 ____，运行次数 ____，通过 ____，失败 ____，未运行 ____（原因见报告）。
- [ ] 7.3（建议）同一条命令用 `--phases 0,1,2,3,4`，把 PH-4 的套件（`rooms-build`、`rooms-demo`、`several-roles`、`ops-two-buks`）也跑一遍。

## 8. 收尾

- [ ] 8.1 `python3 verify/acceptance/ph4/kit4.py check verify/reports/ph4-5/host/*.json verify/reports/ph4-5/upgrade/*.json verify/reports/ph4-5/demo/*.json`：每个报告 `signature valid`，没有 `dry run` 标记（被报告引用的原始文件打印 “not a report of the kit”，是正常的）。
- [ ] 8.2 把签过字的清单扫描成 PDF 放进 `verify/reports/ph4-5/people/`。
- [ ] 8.3 填写并签署 `verify/reports/ph4-5/acceptance-record.md`。
- [ ] 8.4 提交 `verify/reports/ph4-5/`。**运行密钥、`~/ubos-acceptance/` 和所有密码留在主机上，不进仓库。**

## 偏差记录

| 步骤 | 时间 | 看到了什么 | 怎么处理的 |
|---|---|---|---|
| | | | |
| | | | |

管理员签名：____________　　日期：____________
