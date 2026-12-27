# 订会议室的人清单（R1）—— SCN-701、702、703、704、705、706、707

姓名：____________　　用户名：____________　　浏览器：____________

- 地址：`https://<域名>/app/`。登录页填 **Username**、**Password**，点 **Sign in**。
- 界面是英文的，本清单里**加粗的英文**就是屏幕上的字。界面用法见 `00-overview-zh.md` 第 7 节，先读一遍。
- **时间都是 UTC**（北京时间减 8 小时）；日期和时段（B1、B4 …）在总览第 4.1 节。每天请在北京时间 09:30 之后操作。
- 看到的和清单不一样：不要重试绕过，写进最后的“偏差”栏并截图。

**怎样订会议室：** 导航 **Room** → 点会议室的名字 → **Book** → 填 **Title**、**Start**、**End**（UTC）→ 点表单下方的 **Book** 按钮。
**怎样看日历：** 导航 **Rooms policy** → 点那一条记录 → **Calendar** → **From**、**To** 选日期 → 点 **Calendar** 按钮。
**怎样打开一条预订：** 导航 **Booking**，在列表里点预订的标题；或在日历结果的 **Booking** 一栏点链接。

## 1. SCN-701 不需要审批的会议室，订了就确认（D1）

- [ ] 1.1 登录。导航里有 **Inbox**、**Room**、**Booking**、**Rooms policy**；**没有** **Employee**、**Leave request** 等请假系统的页面。（SCN-707：只有 `rooms` 角色的人看不到 `leave`。）
- [ ] 1.2 点 **Room**：列表里有 Atlas、Birch、Boardroom。
- [ ] 1.3 看 D3 全部会议室的日历（**From**、**To** 都选 D3）：结果里没有任何预订。
- [ ] 1.4 订 **B1**：Atlas，D3 `02:00`–`03:00`，**Title** 填 `Design review`。→ **Done.**，结果里状态是 `confirmed`，申请人是你。
- [ ] 1.5 点结果里的预订链接：状态 **Confirmed**，会议室 Atlas，标题 Design review；有 **Cancel** 和 **Move** 两个可用的动作。点 **Inbox**：“Nothing waits for you.”（不需要审批的会议室不进任何人的收件箱。）
- [ ] 1.6 再看 D3 的日历：一行——Start `02:00`，Room Atlas，Booking Design review，Requester 你的姓名，Status Confirmed。
- [ ] 1.7（A1）订 **X1**：Atlas，D3 `02:05`–`03:00`。→ **不成功**，红字以 `invalid_slot` 开头（开始和结束必须是 15 分钟的整数倍）。日历里没有多出预订。
- [ ] 1.8（A2）订 **X2**：Atlas，**今天（D1）** `00:00`–`00:15`（已经过去）。→ 不成功，红字以 `slot_in_past` 开头。

## 2. SCN-703 需要审批的会议室（D1）

- [ ] 2.1 订 **B4**：Boardroom，D3 `05:00`–`07:00`，标题 `Offsite`。→ **Done.**，状态 `pending`。
- [ ] 2.2 点 **Inbox**：**YOUR REQUESTS THAT WAIT FOR A DECISION (1)** 下有 Offsite 的条目，**没有 Approve 按钮**。打开预订：状态 **Pending**；页面上没有能批准它的动作（**Reject** 是灰的）。（A2：申请人自己不能批准。）
- [ ] 2.3 会议室负责人 R2 批准之后（`03-room-manager-zh.md` 2.2）：刷新，状态 **Confirmed**。点 **History**：最上面一条 Pending → Confirmed，写着 “Approved by <R2 姓名>” 和时间（UTC）。Inbox 里不再有它。
  （【待 BPA 1.0.1】3e 之后页面上另有“谁决定、何时决定”两栏（decided by / decided at）；届时在这里核对。）

## 3. 第二天早上到点的两条预订（D1 提交）

- [ ] 3.1 订 **B7**：Boardroom，**D2** `01:00`–`01:30`（北京时间 D2 09:00），标题 `Expiry test`。→ 状态 `pending`。**这条不要取消；R2 也不会处理它。**
- [ ] 3.2 订 **B9**：Atlas，**D2** `01:00`–`01:15`，标题 `Stand-up`。→ 状态 `confirmed`。

## 4. SCN-705 A1 没有人处理的预订到点自动过期（D2，北京时间 09:30 以后）

- [ ] 4.1 打开 **B7**（Expiry test）：状态 **Expired**，没有人手工改过。**Inbox** 里没有它。点 **History**：最上面一条是 Pending → Expired，时间是 D2 `01:0x AM UTC`。
- [ ] 4.2 看 D2 的日历：B7 不在里面（不再占着时段）；选上 **Include ended bookings** 后出现，Status 是 Expired。

## 5. SCN-704 取消，时段重新空出（D2）

- [ ] 5.1（A3）打开 **B9**（Stand-up，时段已在今天早上结束），点 **Cancel** → 表单里再点 **Cancel** 按钮。→ **不成功**，红字以 `not_cancellable` 开头；状态仍是 **Confirmed**。点 **Back** 离开表单。
- [ ] 5.2 打开 **B1**（Design review），点 **Cancel** → 表单里点 **Cancel** 按钮（不用填原因）。→ **Done.**；状态 **Cancelled**。D3 的日历里不再有它。
- [ ] 5.3（A2）再打开 B1：**Cancel**、**Move** 都是灰的，已经没有可用的动作。（已取消的预订仍然读得到，**History** 里有 Created、Cancelled 两条——没有任何预订被删除。）
- [ ] 5.4（A1）打开 R4 的 **B3**（Birch 的 Interviews，从日历的链接进去），点 **Cancel** → 表单里点 **Cancel** 按钮。→ **不成功**，红字以 `not_allowed` 开头；B3 仍是 **Confirmed**。
- [ ] 5.5 会议室负责人 R2 取消你的 **B4**（Offsite）之后（`03-room-manager-zh.md` 3.1）：打开 B4，状态 **Cancelled**，页面上有原因 “Room closed for repair”；**History** 最上面一条写的是 R2 的姓名。

## 6. SCN-706 日历和预订的历史（D2，在 R4 做完 `05-both-roles-zh.md` 第 3 节之后）

- [ ] 6.1 看 **D3 全部会议室**的日历。按开始时间、再按会议室名排序，应为（做完 5.2、R4 的 B8 和改期、R2 的改期之后）：

  | Start | Room | Booking | Status |
  |---|---|---|---|
  | 02:00 | Atlas | Retro | Confirmed |
  | 02:00 | Birch | Interviews | Confirmed |
  | 04:00 | Atlas | Planning | Confirmed |
  | 10:00 | Boardroom | Managers | Confirmed（R3 还没再批准时是 Pending） |

  已取消的 B1、B4 和被驳回的 B5 **不在**表里。实际看到的行数：____
- [ ] 6.2（A1）同一天，选上 **Include ended bookings**：多出 Design review（Cancelled）、Offsite（Cancelled）、Workshop（Rejected）三行。
- [ ] 6.3 看 **Atlas** 从 D2 到 D3 的日历（**Room** → Atlas → **Calendar**）：只有 Atlas 的预订，按开始时间排序（Stand-up、Retro、Planning）。
- [ ] 6.4 日历显示 Atlas D3 `06:00`–`07:00` 空着：订 **B12**，标题 `Sync`。→ `confirmed`。（日历说空的时段，订得上。）
- [ ] 6.5 **Rooms policy** → **My bookings** → 点按钮：你所有状态的预订都在——Design review（cancelled）、Offsite（cancelled）、Expiry test（expired）、Stand-up（confirmed）、Sync（confirmed）。
- [ ] 6.6（A2）打开 R2 的 **Managers**（从日历链接进去），点 **History**：依次有提交、批准、改期（回到 Pending）、再次批准等各步，每步有人名和时间。（R3 最后取消它之后共五步，见 `04-rooms-admin-zh.md` 3.3。）

## 7. SCN-707 看不到另一个系统（D2）

- [ ] 7.1 提交 **B13**：Boardroom，D3 `12:00`–`13:00`，标题 `Quarter review`。→ `pending`。（R2 会在同一个收件箱里把它和一条请假申请一起批准。）
- [ ] 7.2 请管理员给你一个请假系统里员工记录的地址（`https://<域名>/app/#/o/<编号>`），在浏览器里打开：页面显示找不到（not found），**没有**任何员工的姓名或数据。
- [ ] 7.3 R2 批准后：B13 状态 **Confirmed**。

## 8.【待 BPA 1.0.1】SCN-705 决定经接口被驳回（D2）

> 这一节要等带 BPA 1.0.1 的版本；在那之前**不做**，在验收记录里写“待定稿”。

- [ ] 8.1 订 **B10**：Boardroom，D3 `11:00`–`12:00`，标题 `Review`。→ `pending`。
- [ ] 8.2 R2 在管理员的终端上经接口驳回这条决定之后（管理员清单 5.5）：打开 B10，状态 **Rejected**（在同一步里变的，不用等到点）；Inbox 里不再有它；D3 的日历里 `11:00`–`12:00` 空着。

## 偏差记录

| 步骤 | 时间 | 看到了什么 |
|---|---|---|
| | | |
| | | |

我确认以上打勾的步骤是我本人用自己的账号在浏览器里完成的，看到的结果与清单一致（偏差已写明）。

签名：____________　　日期：____________
