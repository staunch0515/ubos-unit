# 会议室负责人（审批人）清单（R2 = 请假系统的经理 A2）—— SCN-703、704、705、706、707

姓名：____________　　用户名：____________（就是请假系统的账号）　　浏览器：____________

- 地址：`https://<域名>/app/`。管理员给你加了 `rooms.user` 角色之后，**请先退出再登录一次**。
- 界面是英文的，本清单里**加粗的英文**就是屏幕上的字。界面用法见 `00-overview-zh.md` 第 7 节；**时间都是 UTC**；时段代号（B4、B5 …）在总览第 4.1 节。
- 你是 **Boardroom** 的负责人：它的预订要你批准。待你审批的在 **Inbox** 的 **WAITING FOR YOUR APPROVAL (n)** 下面，条目上有会议标题、**Approve**、**Reject**。
- **重要：B7（标题 Expiry test）不要点任何按钮**——它要在 D2 早上自动过期（SCN-705 A1）。
- 请假系统里你作为经理的步骤在 `06-leave-again-zh.md`；其中 L9 和这里的 B13 要在**同一个 Inbox** 里处理（第 5 节）。

## 1. SCN-707 一个导航、两个系统（D1，重新登录后）

- [ ] 1.1 导航里**同时**有请假系统的页面（**Employee**、**Leave request** …）和会议室的页面（**Room**、**Booking**、**Rooms policy**）。
- [ ] 1.2 打开 **Room** → Boardroom：**Requires approval** 为是，**Room manager** 是你的姓名，**Capacity** 16。

## 2. SCN-703 批准与驳回（D1）

- [ ] 2.1 R1 提交 B4（Offsite）后，点 **Inbox**：**WAITING FOR YOUR APPROVAL** 下有 Offsite 的条目（申请人 R1）。打开预订看一眼：Boardroom，D3 `05:00`–`07:00`，状态 **Pending**。
- [ ] 2.2 回到 **Inbox**，在 Offsite 的条目上点 **Approve**。→ 页面上方 “Approved.”，条目消失。打开 B4：状态 **Confirmed**；**History** 最上面有 “Approved by <你的姓名>”。
- [ ] 2.3（A1）R4 提交 B5（Workshop，`08:00`–`09:00`）后，在 Inbox 的条目上点 **Reject** → 出现预订的 **Reject** 表单 → **Reason** 填 `Board meeting` → 点 **Reject** 按钮。→ 条目消失；B5 状态 **Rejected**，页面上有 **Reason** Board meeting、**Decided by** 你的姓名、**Decided at** 时间。
- [ ] 2.4（A1）不填 **Reason** 驳回是做不了的：表单要求必填（可在 2.3 时先空着点一次 **Reject** 试试，表单不提交）。
- [ ] 2.5 D3 的日历：`08:00`–`09:00` 的 Boardroom 空着（被驳回的不占时段）。

## 3. SCN-703 A3 负责人自己的预订由会议室管理员审批（D1）

- [ ] 3.1 订 **B6**：**Room** → Boardroom → **Book**，D3 `09:00`–`10:00`，标题 `Managers`。→ `pending`。
- [ ] 3.2 点 **Inbox**：Managers 在 **YOUR REQUESTS THAT WAIT FOR A DECISION** 下面，**没有 Approve 按钮**；**WAITING FOR YOUR APPROVAL** 下没有它。打开 B6：**Assigned to** 是会议室管理员 R3，不是你。
- [ ] 3.3 R3 批准后（`04-rooms-admin-zh.md` 2.1）：B6 状态 **Confirmed**。

## 4. SCN-704 负责人取消别人的预订；改期后重新审批（D2）

- [ ] 4.1 打开 R1 的 **B4**（Offsite，已确认），点 **Cancel** → **Reason** 填 `Room closed for repair` → 点 **Cancel** 按钮。→ 状态 **Cancelled**，**Cancelled by** 是你。D3 的日历里 Boardroom `05:00`–`07:00` 空出。
  （不填原因时被拒：红字以 `reason_required` 或必填提示开头——负责人和管理员取消别人的预订必须写原因。看到的字样：__________）
- [ ] 4.2（A5）打开你自己的 **B6**（Managers，已确认），点 **Move** → **Start**、**End** 改为 D3 `10:00`–`11:00` → 点 **Move** 按钮。→ 状态回到 **Pending**（需要审批的会议室，改期后重新审批）；Inbox 里它又出现在 **YOUR REQUESTS THAT WAIT FOR A DECISION** 下。
- [ ] 4.3 R3 再次批准后：B6 状态 **Confirmed**，时间是 `10:00`–`11:00`。

## 5. SCN-707 一个收件箱、两个系统的决定（D2）

前提：R1 已提交 B13（Quarter review）；员工 A1（= R4）已提交请假 L9（年假 1 天）。

- [ ] 5.1 点 **Inbox**：**WAITING FOR YOUR APPROVAL (2)** 下**同时**有——一条请假审批（“Grant: Leave approval step …”，**REQUEST** 是 L9 的名称）和一条会议室预订的决定（Quarter review）。两条在同一个列表里。
- [ ] 5.2 在请假的条目上点 **Approve** → “Approved.”。在预订的条目上点 **Approve** → “Approved.”。Inbox 清空。
- [ ] 5.3 打开 B13：**Confirmed**。打开 L9（**Leave request**）：**Approved**。（员工年假余额少 1 天，由员工在 `05-both-roles-zh.md` 4.4 核对。）
- [ ] 5.4 打开 **Employee** → 自己：请假的余额表照常显示；打开 **Rooms policy** → **My bookings**：只有你自己的预订（Managers）。两个系统互不影响。

## 6. SCN-705 A1 到点自动过期（D2，北京时间 09:30 以后）

- [ ] 6.1 **Inbox** 里没有 B7（Expiry test）——你没有处理过它，它在 D2 `01:00` UTC 自动结束。打开 B7（导航 **Booking** 列表）：状态 **Expired**。

## 7.【待 BPA 1.0.1】SCN-705 决定经平台接口被驳回、被撤回（D2）

> 依赖 FR-FLOW-047（BPA 1.0.1，3e）。在带 BPA 1.0.1 的版本安装之前**不做**这一节。
> 现在 Inbox 的 **Reject**、**Withdraw** 按钮走的是预订自己的动作（DEC-135）；3e 之后按钮的走法和这里的字样以定稿为准。

- [ ] 7.1 R1 提交 B10（Review，Boardroom D3 `11:00`–`12:00`）后，它出现在你的 **WAITING FOR YOUR APPROVAL** 下。**不要在浏览器里点**。
- [ ] 7.2 到管理员的终端，管理员输入 `decision.py … reject --username <你的用户名> --title "Review" --comment "Board meeting"`，**你自己输入密码**。→ 打印 `DONE: … the booking 'Review' is rejected`。
- [ ] 7.3 回到浏览器刷新 **Inbox**：Review 的条目不在了。打开 B10：状态 **Rejected**，**Reason** 为 Board meeting，**Decided by** 是你。没有任何“待审批但没有决定”的预订留下。
- [ ] 7.4（第 3 步）R4 提交 B11（Review 2，同一时段）并在自己的 Inbox 里点 **Withdraw** 之后：你的 Inbox 里 B11 的条目消失；打开 B11：状态 **Cancelled**。

## 偏差记录

| 步骤 | 时间 | 看到了什么 |
|---|---|---|
| | | |
| | | |

我确认以上打勾的步骤是我本人用自己的账号在浏览器里完成的，看到的结果与清单一致（偏差已写明）。

签名：____________　　日期：____________
