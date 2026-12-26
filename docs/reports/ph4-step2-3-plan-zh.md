# PH-4 步骤 2 与步骤 3 详细计划(待确认)

日期:2026-12-26 · 依据:DEC-137(UBS-PH-4 §11)、DEC-129、DEC-130、DEC-134 … DEC-136、FR-FLOW-047、
FR-ROOMS-011 … -042、SCN-701 … -707、`verify/reports/ph3-8/rehearsal/README.md`、`buks/leave/`(2.0)。
本文件只是计划:不改代码、不改规格、不改 `standard/`。确认后各部分按"一部分一个 PR"执行,并记为决定。

## 0. 理解

- 步骤 2 关掉 PH-3 留下的 9 项(EXIT-4-17,VER-SCN-4500);步骤 3 做第二个小 Buk `rooms`(EXIT-4-18,VER-SCN-4510)。
- 步骤 1(BPA 1.0.1)要等您签 `bpa-v1.0.0`(RSK-048)。所以两步都拆成"不等步骤 1 的部分"和"等步骤 1 的部分",前者现在就能做。
- 内核、节点、Web 客户端里不得出现 `rooms` / `leave` 专用代码(MET-BIZ-008);`rooms` 不得有为绕开内核缺口而存在的对象或端口(MET-BIZ-009)。

## 1. 步骤 2 — PH-3 遗留项

### 1.1 逐项

| 项 | 现状(读代码所得) | 修法 | 层 / 是否等 1.0.1 | 验证 | 量 |
|---|---|---|---|---|---|
| DEC-136 第 2 项:阶梯最后一级 | `buks/leave/v2.0/logic/leave.yaml` 的 `overdue`:`next >= count(this.ladder)` 时返回 `null`,工作流 `leave.approval` 结束;内核 30 天后让待决变更过期(`crates/ubos-dvm/src/pending.rs`,`DEFAULT_EXPIRY_DAYS`),请求仍 `pending`、预留天数不放、不在任何收件箱 | 用 FR-FLOW-047 的通知:`leave` 声明"待决变更过期 → 请求被系统拒绝,原因 `approval_expired`,释放预留天数"(同 `year_end` 的做法) | Buk(`leave` 2.1);**等步骤 1** | 发布场景用时钟推过 30 天;VER-SCN-4500 第 1 步 | S |
| DEC-136 第 3 项:Reassign 之后 | `approve` / `decline` 里 `log` 记的是 `this.approver`(原审批人);`decline` 的守卫是 `ctx.principal == this.approver_principal`,接手的人过不了守卫,所以收件箱不给 Reject(IF-NOD-073 `instead`) | 通知带上"实际决定人";改派时也通知 Buk,由 Buk 更新 `approver`、`approver_principal`、`readers` | Buk(`leave` 2.1)+ 步骤 1 的条款;**等步骤 1**(见决定 3) | 发布场景的 `reassign` 步骤后分别批准、拒绝;Buk 记录与内核历史同名 | M |
| D-3 余额无数字 | 逻辑 `balance`:`account.entries == 0` 时 `return null`;Web 的 `Port.tsx` 对 `null` 只显示"Done." | Buk 返回 0 / 0;Web 对查询端口的空结果显示"无结果"而不是"Done."(通用) | Buk + Web;不等 | 浏览器场景;`forge test` | S |
| D-4 两个"Reason" | `model/leave.yaml` 第 118、127 行:`reason_code` 与 `reason` 标签都是 `Reason` | `reason` 标签改为 `Rejection reason`(只改标签,非破坏性变更) | Buk;不等 | `forge verify --previous`;浏览器场景 | S |
| D-5 短标识、原始引用、两个空选项 | `clients/web/src/format.ts` 的 `short()` 取 UUID 前 8 位,样例员工都以 `1eafe000` 开头;读者无权读的引用在 `show.tsx` 的 `named()` 里落到原文(`ubos://acme/Employee/a3`);`edit.tsx` 给可选枚举加"—",而 `reason_code` 自己有值 `none` | Web:短标识取能区分的尾段;无权读的引用统一显示"(不可见)"加尾段,不显示 URI;参数声明了 `default` 的可选枚举不再加"—"并预选默认值。Buk:`request` 的 `reason_code` 声明 `default: none` | Web + 节点 `ui.rs` + Buk;不等 | 浏览器场景(部门列表、请求列表、申请表单) | S–M |
| D-6 `ubos-server --help` | `crates/ubos-node/src/bin/ubos-server.rs` 的 `main` 只认子命令,`--help` 落到默认分支去启动服务,不输出也不结束 | 认 `--help` / `-h` / `help` 和未知参数:打印用法后退出(0 / 2) | 节点;不等 | 运维工具集加一条检查 | S |
| `eq_denied`(DEC-129) | 行策略在索引扫描之后逐行判定(DSN-DVM-820;`crates/ubos-dvm/src/authz.rs`、`ubos-authz` 的 `Compiled::uniform`);整页被拒时要扫完并逐行记拒绝,0.3–0.5 s,MET-PERF-016 未达 | 把静态分析认得的简单条件(`resource.字段 == 常量或 context.principal`、`resource.列表.contains(context.principal)`)下推为扫描谓词;认不得的仍逐行;返回的行不变 | 内核;不改标准(结果不变,只变快);不等 | `ubos-bench query` 与 `ubos-edge-bench` 的 `eq_denied` ≤ 100 ms p95;两种路径结果逐行相同的性质测试 | L(见决定 4) |
| 视图模式名与字段顺序(DEC-130 报告) | 内核 `view` 操作与 `ui.rs` 用 `detail` / `form` / `list` / `card`(`ui.rs` 的 `MODES`;`views.rs` 第 443 行),标准是 `view` / `edit` / `create` / `list` / `card` / `print`(`views.rs` 的 `VIEW_MODES`);`List.tsx` 把必填字段排前并截到 7 列,不是声明顺序 | 视图载荷改用标准模式名(对象:`view`、`edit`;类:`create`、`list`);列表列按声明顺序取前 7 列;IF-DVM-014 与 DSN-WSP 的视图条目加阶段说明 | 内核 `views.rs` + 节点 `ui.rs` + Web;不改标准;不等 | VER-SCN-4500 第 4 步:载荷与 `resolve_view` 的结果逐项比较;浏览器场景 87 项重跑 | M |
| FR-PKG-073:移除 `PlatformSchedule` | 类已退役但仍由创世 Buk `system` 声明(`platform.rs` 的 `RETIRED_SCHEDULE_CLASS`);`genesis.rs` 的 `install` 遇到已装另一版本直接拒绝("genesis upgrades come in PH-3") | `system` 出新版本(无该类);节点启动时对每个 VAE **提出**升级变更集而不是直接改 `main`(DSN-NOD-421);变更集里先结束残留的 `PlatformSchedule` 对象,再去掉类;合并前节点照常工作 | 节点 + 创世清单;若内核的升级检查不允许去掉类,是条款发现,报您后进 1.0.1(见决定 6) | VER-SCN-4500 第 5 步:旧创世的 Server 升级,每个 VAE 一个变更集,`leave` 的日程照常触发;运维工具集 | L |

### 1.2 分部分(互不碰同一批文件,2a–2d 可并行)

| 部分 | 内容 | 碰的文件 | 依赖 |
|---|---|---|---|
| 2a | `leave` 2.1 的第一批:D-3(Buk 侧)、D-4、`reason_code` 默认值;`v2.1/` 目录、`build.sh` 的 2.0 → 2.1 升级验证 | `buks/leave/` | 无 |
| 2b | Web UI:D-3(Web 侧)、D-5、视图模式名与字段顺序;浏览器场景随之更新 | `clients/web/`、`crates/ubos-node/src/ui.rs`、`crates/ubos-dvm/src/views.rs`、`verify/scenarios/web/` | 无 |
| 2c | 节点:D-6;FR-PKG-073 创世升级 | `crates/ubos-node/src/bin/ubos-server.rs`、`genesis.rs`、`genesis/`、`platform.rs`、`upgrade.rs`、`server.rs` | 无 |
| 2d | 内核:`eq_denied` | `crates/ubos-authz/`、`crates/ubos-dvm/src/authz.rs`、`crates/ubos-query/`、基准程序 | 无 |
| 2e | `leave` 2.1 的第二批:DEC-136 第 2、3 项,用通知;`leave` 2.1 只发布一次 | `buks/leave/v2.1/` | **步骤 1**;2a |
| 2f | 收尾:VER-SCN-4500 全部六步、SCN-601 … -608 与演示(97 项)在两种后端重跑、步骤报告、EXIT-4-17 | `verify/reports/ph4-2/`、记录 | 2a–2e |

说明:`leave` 2.0 不动(验收构建 `75c814d` 用的就是它);修复都进 `leave` 2.1,在步骤 4、5 原地升级。

## 2. 步骤 3 — `rooms` Buk

### 2.1 类与字段(命名空间 `rooms`,Forge 项目 `buks/rooms/v1.0/`,结构同 `leave` 2.0)

| 类 | 字段 | 状态(生命周期) | 端口 |
|---|---|---|---|
| `Room` | `name`(键)、`capacity`(整数 ≥ 1)、`requires_approval`(布尔)、`manager`(主体,可空) | `active`、`retired` | `book {title, start, end}`(可串行化、可重试);`calendar {from_day, to_day, include_final?}`(查询);`set_approval {requires_approval, manager?}`;`retire` |
| `RoomsPolicy`(单例,种子数据) | `administrator`(主体) | — | `set_administrator {principal}`;`calendar {from_day, to_day, room?, include_final?}`(全部房间);`my_bookings`(查询) |
| `Booking` | `room`(引用)、`requester`(主体)、`title`、`start`、`end`(instant,UTC)、`submitted_at`、`decider`(被指派的人)、`decided_by`、`decided_at`、`reason`、`cancelled_by` | `pending`、`confirmed`、`rejected`、`cancelled`、`expired`;后三个终态,无转出 | `confirm`(隐藏,需审批)、`reject {reason}`、`cancel {reason?}`、`move {start, end}`(可串行化、可重试)、`expire`(隐藏) |

- 不设 `BookingAction` 之类的流水类:FR-ROOMS-042 的历史直接读内核的对象历史(Web 的 History 页已能显示谁、何时、状态与字段的变化);拒绝与取消的原因是 `Booking` 的字段。
- 人不建类:请求人、房间管理员、会议室管理员都是主体(DID),不引用 `leave` 的 `Employee`(FR-ROOMS 第 7 条:两个包互不依赖)。见决定 8。
- 校验:`manager_required`(类校验:`requires_approval` 为真则 `manager` 非空)、`manager_is_administrator`(在 `set_approval` 与 `set_administrator` 的逻辑里双向检查)、`room_retired`、`not_requester`(守卫 `ctx.principal`)、`invalid_slot`(三条规则各带规则名)、`slot_in_past`(`now()`)。拒绝的业务名是消息首词,映射到一个已登记的错误码(同 `leave`)。

### 2.2 重叠规则(FR-ROOMS-023,RSK-055)

- 做法:`Room.book` 与 `Booking.move` 声明 `serializable: true`、`retryable: true`。逻辑查询本房间与新时段相交、且状态为 `pending` 或 `confirmed` 的预订(`move` 排除自己);有则 `fail`,`details.slots` 列出每个挡路时段的起止;无则创建。
- 并发:内核在提交时重新比较读集,读集含逻辑里查询的结果(`TXN.READ_SET_CHANGED`,STD-TXN-022、-023;PH-3 部分 4d,LV-23)。同时提交的两个重叠预订,后到者重跑,重跑时查到先到者,被 `room_occupied` 拒绝——正好一个被接受。`crates/ubos-dvm/tests/read_sets.rs` 已用中性数据(`Hold`:对某物的预留)证明了同样的形状。
- 结论:**预计 BPA 1.0 不改内核就能表达**,不需要"锁对象"或"时段格子对象"之类的变通。但按 RSK-055,这要先试再信:部分 3a 就是这个试验。
- 日历与规则同源(FR-ROOMS-041):`calendar` 与 `book` 调用同一个逻辑函数 `held(room, from, to)`。
- 试验若失败:是条款发现,报您决定(进步骤 1 的 1.0.1,或写明为包的限制);绝不写包专用代码。

### 2.3 审批、决定的每种结束、取消与改期

- **只对需要审批的房间**(FR-ROOMS-031):`book` 的逻辑读房间。不需审批 → 直接 `confirmed`,不产生任何待决变更。需审批 → `pending`,`decider` = 房间管理员(请求人就是管理员时 = 会议室管理员),然后以延迟方式调用 `confirm`,内核存为待决变更。
- **复用内核审批**(同 `leave` 2.0):治理表 `rooms.approvals` 声明 `confirm` 需 1 个审批,审批人取自对象(`approvers: "this.decider"`);请求人永不审批自己的(内核规则)。`confirm` 声明 `ui: {hidden: true, approval: {object: 自身, reject: reject, withdraw: cancel}}`(DEC-135):收件箱的 Reject / Withdraw 就是预订自己的 `reject` / `cancel` 端口。
- 审批通过 → 待决变更被应用,`confirm` 的变更(转为 `confirmed`,记 `decided_by`、`decided_at`)在同一提交里落地,不需要 `leave.decided` 那样的后续工作流。
- **每种结束都到达预订**(FR-ROOMS-033,SCN-705):用 FR-FLOW-047 的通知声明——被拒绝 → `rejected`;被请求人撤回 → `cancelled`;过期 → `expired`。经 REST / UBTP 结束待决变更也一样。**这一段等步骤 1。**
- 时段开始仍未决定 → `expired`:工作流 `rooms.approval`(询问 → 定时器 `due: start` → `expire`)。审批规则的 `expires_in` 是固定时长,表达不了"到时段开始",所以用定时器;这是工作流的正常用法,不是变通。
- **取消**(FR-ROOMS-024):`cancel` 的状态限定为 `pending`、`confirmed`;守卫:请求人,或房间的 `manager`,或 `administrator`(后两者必须给原因);时段已结束 → `not_cancellable`。
- **改期**(FR-ROOMS-025,Should):`move` 对新时段跑 2.2 的规则并排除自己;需审批房间的已确认预订回到 `pending` 并重新询问;被拒绝的改期不留痕迹。

### 2.4 日历列表与生成的 Web UI(RSK-056)

- 今天 Web UI 能做的:类的列表(一页 50 行,在已加载的行上排序、筛选;客户端不发 `where` / `order_by`)、详情、表单、端口页(结果是列表时逐项竖排)、收件箱、历史;`instant` 已有显示与 `datetime-local` 输入控件。
- 日历 = 查询端口 `calendar` 的结果(按开始时间、再按房间名排序,默认不含终态)。不做日历格子(UBS-PH-4 §5 已排除)。
- 需要的通用改进(对每个包都成立,不认类名、字段名):(1)端口结果是"同构记录的列表"时显示为表格,列头用字段标签;(2)结果里的 instant、引用、主体按控件目录显示(时间带时分,主体显示人名);(3)date 参数可预填今天。
- 不做:服务器端排序筛选的通用列表(DSN-WSP-106 的其余部分)——记为发现,不在本阶段。

### 2.5 策略与角色(`sheets/access.yaml`)

| 角色 | 可以 |
|---|---|
| `rooms.user` | 读全部房间与预订(日历对所有使用者公开,含标题);`book`、`move`、`cancel` 自己的;作为被指派人审批(策略只放行"可决定 `Booking` 的待决变更",谁是审批人由审批规则定) |
| `rooms.admin` | 以上,加上维护房间(`set_approval`、`retire`、新建房间)、`set_administrator`、取消任何预订 |

房间管理员不是角色,是数据(`Room.manager`),由守卫判定。逻辑的写入凭"端口来源"放行(STD-LGS-020),没有角色能直接写 `Booking`。策略只提本包的类与动作,与 `leave` 的策略互不引用(SCN-707 的前提)。

### 2.6 样例数据、期望结果、场景、演示

- `buks/rooms/sample/`(同 `buks/leave/sample/` 的做法):`organisation.json`(Atlas 4 座、Birch 8 座、Boardroom 16 座需审批;Ines Moreau 管 Boardroom;Jonas Berg 是会议室管理员;Chen Wei、Dana Okafor、Grace Kim)、`actions-2027-w09.json`(2027-03-01 … 03-05 一周的全部动作,覆盖 SCN-701 … -706 的每个主流程与备选流程)、`tools/expected.py` 独立于实现重算规则,生成 `expected-bookings.csv`、`expected-refusals.csv`、`expected-calendar.csv`;`regen_all.sh` 加 `--check`;CLAUDE.md 规则 6 的"生成文件"清单加这三个文件。
- 随包发布的场景 `tests/shipped.yaml`(`kind: buk`,各自带时钟):`rooms-booking`(SCN-701)、`rooms-overlap`(SCN-702)、`rooms-approval`(SCN-703,用场景的 `approve` / `reject` 步骤)、`rooms-cancel-move`(SCN-704)、`rooms-decision-ends`(SCN-705)、`rooms-calendar`(SCN-706)。SCN-702 A2 的真并发放在 `tests/concurrency.yaml`(不发布,PostgreSQL 上各用各的连接),并在演示里再跑一次。
- 演示 `buks/rooms/demo/run.py`:一条命令,经 Server API 跑完样例周,与三个期望文件逐行比较;内存与 PostgreSQL 16 各一遍。
- 浏览器场景:`verify/scenarios/web/` 增加 SCN-701 … -706(Playwright,每人一个浏览器上下文);VER-SCN-4520 列出验收构建以来 Web 客户端的每处改动并扫描包名。

### 2.7 分部分

| 部分 | 内容 | 依赖 |
|---|---|---|
| 3a | **试验**(RSK-055、RSK-056):在现有内核上用最小模型试 (1) 可串行化端口下的重叠与并发,(2) 审批规则能否只作用于 `confirm`(选择器),否则退回 `leave` 的"步骤对象"形状,(3) L1 对 instant 的表达(15 分钟的倍数、同一天、24:00 作结束),(4) 逻辑里延迟调用端口,(5) 定时器按 instant 到期,(6) `fail` 的 `details` 带时段列表。产出发现清单 RM-1 … 和每条的处置建议,报您后再开 3b | 无 |
| 3b | Buk 主体:模型、逻辑、生命周期、种子、策略;FR-ROOMS-011、-021 … -025、-031、-032、-041、-042;测试与发布场景(SCN-701 … -704、-706);`build.sh`(检查、测试、打包、签名、验证) | 3a |
| 3c | 样例数据、`expected.py`、`regen_all.sh` 的检查、演示脚本 | 无(演示接通要 3b);可与 3b 并行 |
| 3d | Web UI 的通用改进(2.4 的三条)与浏览器场景 | 3b;**2b 之后**(同一批 Web 文件) |
| 3e | 决定的每种结束:FR-ROOMS-033、SCN-705、发布场景 `rooms-decision-ends`、演示里经 REST 拒绝;最终构建、签名、验证;检查记录(0 变通、0 行专用代码);步骤报告,EXIT-4-18 | **步骤 1**;3b、3c |

## 3. 需要您决定的事(每条附建议)

1. **`leave` 的修复怎么发。** 建议:出 `leave` 2.1,只发布一次(2a 先做、2e 在步骤 1 之后补完),2.0 与验收构建不动。
2. **阶梯最后一级过期后请求怎么办(DEC-136 第 2 项)。** 建议:系统拒绝,原因 `approval_expired`,释放预留天数,请求人可重新提交。不建议"重新询问同一个人":那会让请求无限期挂着。
3. **Reassign(DEC-136 第 3 项)。** 建议:步骤 1 的通知条款带上"实际决定人",并把"改派"也列为通知事件(FR-FLOW-047 现在只写了四种结束,需在步骤 1 的计划里补一句)。若您不想扩条款,退路是端口注解让这类条目不提供 Reassign——功能变少,不建议。
4. **`eq_denied` 做到什么程度。** 建议:做"有界下推"(只认简单相等与"列表含本人"),被下推掉的行每页记一条汇总的拒绝记录而不是每行一条(DSN-DVM-805 加阶段说明)。止损线:2d 超出 L 就停,由决定移到 PH-5——两个 Buk 都不依赖它。
5. **视图模式名。** 建议:直接换成标准名,不保留旧名作别名(唯一的客户端是我们自己的)。
6. **创世升级(FR-PKG-073)。** 建议:升级变更集由节点提出、由租户管理员批准后合并(不自动合并),残留的 `PlatformSchedule` 对象在同一变更集里结束;创世 Buk 是否改成 `ubos.buk.v1` 归档(STD-PKG-032),只在"正常升级流程"确实需要时才做,否则留在 PH-5。若内核不允许去掉类,先报您。
7. **重叠规则。** 建议:按 2.2 用可串行化端口,不改标准;3a 试验不过才作为条款发现进 1.0.1;任何情况下不用锁对象。
8. **`rooms` 里的人。** 建议:直接用主体,不建人员类,不引用 `leave`。管理员在表单里选人需要一个通用的"主体选择"控件(字段注解,复用收件箱改派已有的候选人接口);建议放进 3d。
9. **时段的存法。** 建议:`start`、`end` 两个 instant(界面直接显示日期与时分),不用"日期 + 分钟数"。若 3a 发现 L1 对 instant 的校验写得很笨但写得出,就照写并记为 BPA 1.1 的发现,**不**往 1.0.1 里加新函数——勘误应当只是勘误。
10. **日历。** 建议:查询端口 + 通用表格显示,对所有 `rooms.user` 公开(含标题);不做日历格子,不做服务器端通用筛选(RSK-057)。
11. **预订历史。** 建议:读内核对象历史,不建流水类。

## 4. 顺序与下一步

- 现在可并行开工:2a、2b、2c、2d、3a、3c。3a 的发现报您后开 3b;3d 排在 2b 之后。
- 等您签 `bpa-v1.0.0` → 步骤 1 → 2e、3e → 2f 收尾。若签名迟迟不来,按 RSK-048:1.0.1 的条款与用例先在 `standard/` 之外起草,其余部分不受影响。
- 您回复"按默认建议"即按上面 11 条建议执行;确认后记为决定(步骤 2、步骤 3 各一条 DEC),并更新 UBS-PH-4 §11、进度日志与 `docs/HANDOFF.md`。
