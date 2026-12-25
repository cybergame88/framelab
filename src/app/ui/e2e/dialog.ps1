# Điền tên file vào hộp thoại mở/lưu của đúng tiến trình rồi bấm nút chính.
param([int]$ProcessId, [string]$Path)
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Dialog {
  delegate bool Each(IntPtr h, IntPtr p);
  [DllImport("user32")] static extern bool EnumWindows(Each f, IntPtr p);
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr w, Each f, IntPtr p);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32")] static extern int GetDlgCtrlID(IntPtr h);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("user32")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  static string Class(IntPtr h) { var s = new StringBuilder(64); GetClassName(h, s, 64); return s.ToString(); }
  public static bool Accept(int pid, string path) {
    IntPtr edit = IntPtr.Zero, ok = IntPtr.Zero;
    EnumWindows((h, _) => {
      int owner; GetWindowThreadProcessId(h, out owner);
      if (owner != pid || Class(h) != "#32770" || !IsWindowVisible(h)) return true;
      EnumChildWindows(h, (c, __) => {
        int id = GetDlgCtrlID(c);
        if (Class(c) == "Edit" && (id == 1001 || id == 1148) && IsWindowVisible(c)) edit = c;
        if (Class(c) == "Button" && id == 1) ok = c;
        return true;
      }, IntPtr.Zero);
      return false;
    }, IntPtr.Zero);
    if (edit == IntPtr.Zero || ok == IntPtr.Zero) return false;
    SendMessage(edit, 0x000C, IntPtr.Zero, path);
    PostMessage(ok, 0x00F5, IntPtr.Zero, IntPtr.Zero);
    return true;
  }
}
'@
for ($i = 0; $i -lt 50; $i++) {
  Start-Sleep -Milliseconds 300
  if ([Dialog]::Accept($ProcessId, $Path)) { exit 0 }
}
[Console]::Error.WriteLine('khong thay hop thoai'); exit 1
