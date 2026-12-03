## Default Permission

What your app's OWN local frontend needs to open, close and refresh the hosted chat.
It also covers the follow-ups and openers calls (unread count, set_screen, tap/dismiss opener).
It deliberately excludes `allow-bridge`, `allow-events` and `allow-microphone`: those two are granted only
at runtime, to the chat window and its exact allowed https origins, when the chat opens.

#### This default permission set includes the following:

- `allow-open-chat`
- `allow-close-chat`
- `allow-account-changed`
- `allow-unread`
- `allow-refresh-unread`
- `allow-open-conversation`
- `allow-configure`
- `allow-set-screen`
- `allow-opener`
- `allow-tap-opener`
- `allow-dismiss-opener`
- `allow-reset`

## Permission Table

<table>
<tr>
<th>Identifier</th>
<th>Description</th>
</tr>


<tr>
<td>

`busymate-ai:allow-account-changed`

</td>
<td>

Enables the account_changed command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-account-changed`

</td>
<td>

Denies the account_changed command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-bridge`

</td>
<td>

Enables the bridge command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-bridge`

</td>
<td>

Denies the bridge command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-close-chat`

</td>
<td>

Enables the close_chat command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-close-chat`

</td>
<td>

Denies the close_chat command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-configure`

</td>
<td>

Enables the configure command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-configure`

</td>
<td>

Denies the configure command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-dismiss-opener`

</td>
<td>

Enables the dismiss_opener command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-dismiss-opener`

</td>
<td>

Denies the dismiss_opener command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-events`

</td>
<td>

Enables the events command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-events`

</td>
<td>

Denies the events command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-microphone`

</td>
<td>

Enables the microphone command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-microphone`

</td>
<td>

Denies the microphone command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-open-chat`

</td>
<td>

Enables the open_chat command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-open-chat`

</td>
<td>

Denies the open_chat command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-open-conversation`

</td>
<td>

Enables the open_conversation command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-open-conversation`

</td>
<td>

Denies the open_conversation command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-opener`

</td>
<td>

Enables the opener command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-opener`

</td>
<td>

Denies the opener command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-refresh-unread`

</td>
<td>

Enables the refresh_unread command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-refresh-unread`

</td>
<td>

Denies the refresh_unread command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-reset`

</td>
<td>

Enables the reset command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-reset`

</td>
<td>

Denies the reset command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-set-screen`

</td>
<td>

Enables the set_screen command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-set-screen`

</td>
<td>

Denies the set_screen command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-tap-opener`

</td>
<td>

Enables the tap_opener command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-tap-opener`

</td>
<td>

Denies the tap_opener command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:allow-unread`

</td>
<td>

Enables the unread command without any pre-configured scope.

</td>
</tr>

<tr>
<td>

`busymate-ai:deny-unread`

</td>
<td>

Denies the unread command without any pre-configured scope.

</td>
</tr>
</table>
