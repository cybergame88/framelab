# Đưa ra danh sách thiết bị USB của máy này qua usb-share, máy kia chọn. -Clean: thôi chia sẻ mọi thiết bị và gỡ usbipd-win.
param([switch]$Clean, [string]$Usbipd)
# Chạy được cả ở PowerShell 32-bit: khi đó $env:ProgramFiles trỏ sang nhánh x86, còn ProgramW6432 thì không.
$programs = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
# Chỉ dùng lệnh có sẵn của chính bản PowerShell này, không theo biến do chương trình khác truyền xuống.
$env:PSModulePath = "$PSHOME\Modules"
if (-not $Usbipd) { $Usbipd = "$programs\usbipd-win\usbipd.exe" }
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$msi = Join-Path $PSScriptRoot 'usbipd-win_5.3.0_x64.msi'
$sha = '1C984914AEC944DE19B64EFF232421439629699F8138E3DDC29301175BC6D938'

function Test-Admin {
    ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')
}

function Test-VirtualBox {
    $hklm = [Microsoft.Win32.RegistryKey]::OpenBaseKey('LocalMachine', 'Registry64')
    [bool]$hklm.OpenSubKey('SOFTWARE\Oracle\VirtualBox') -or (Test-Path "$programs\Oracle\VirtualBox")
}

# Chạy usbipd và dừng nếu nó báo lỗi.
function Invoke-Usbipd {
    & $Usbipd @args
    if ($LASTEXITCODE) { throw "usbipd $args dừng với mã $LASTEXITCODE" }
}

function Get-UsbDevice {
    $state = (Invoke-Usbipd state | Out-String | ConvertFrom-Json)
    @($state.Devices)
}

function Close-Port {
    # usbipd-win cho cả mạng nội bộ nối vào cổng 3240 mà không hỏi; usb-share chỉ cần nối trong máy.
    Get-NetFirewallRule -DisplayName usbipd -ErrorAction SilentlyContinue | Disable-NetFirewallRule
    $open = @(Get-NetFirewallRule -DisplayName usbipd -ErrorAction SilentlyContinue | Where-Object Enabled -eq 'True')
    if ($open.Count) { throw 'Không chặn được cổng 3240 của usbipd trên tường lửa' }
}

function Install-Usbipd {
    if ((Get-FileHash $msi -Algorithm SHA256).Hash -ne $sha) { throw 'File cài usbipd-win không đúng bản gốc, hãy chép lại gói' }
    Write-Host ''
    Write-Host 'Máy này chưa có usbipd-win. Sắp cài usbipd-win 5.3.0 kèm driver VBoxUSBMon.' -ForegroundColor Yellow
    Write-Host 'Có người báo driver này gây màn hình xanh trên Windows 11. Hãy lưu mọi việc đang làm trước.' -ForegroundColor Yellow
    if ((Read-Host 'Gõ CAI để cài, phím khác để thôi') -cne 'CAI') { return $false }
    $p = Start-Process msiexec.exe -ArgumentList '/i', "`"$msi`"", '/passive', '/norestart' -Wait -PassThru
    if ($p.ExitCode -eq 3010) { Close-Port; throw 'Đã cài, cần khởi động lại Windows rồi chạy lại 2-chia-se.cmd' }
    if ($p.ExitCode) { throw "Bộ cài dừng với mã $($p.ExitCode)" }
    $true
}

function Start-Share {
    if (Test-VirtualBox) {
        if (Get-Process VirtualBoxVM, VBoxHeadless -ErrorAction SilentlyContinue) { throw 'Máy ảo VirtualBox đang chạy. Hãy lưu việc và tắt hẳn máy ảo rồi chạy lại' }
        Write-Host 'Máy này có VirtualBox, dùng chung driver với usbipd-win. USB trong máy ảo có thể hỏng, phải cài lại VirtualBox.' -ForegroundColor Red
        if ((Read-Host 'Gõ CHAP NHAN để tiếp tục, phím khác để thôi') -cne 'CHAP NHAN') { return }
    }
    $build = [Environment]::OSVersion.Version.Build
    if ($build -lt 17763) { throw "Windows bản dựng $build quá cũ, usbipd-win cần Windows 10 1809 (17763) trở lên" }
    if (-not (Test-Path $Usbipd) -and -not (Install-Usbipd)) { return }
    if (-not (Test-Path $Usbipd)) { throw "Đã cài nhưng không thấy $Usbipd" }
    Close-Port

    # Thiết bị đã chia sẻ từ trước thì để nguyên khi xong.
    $before = @(Get-UsbDevice | Where-Object PersistedGuid | ForEach-Object PersistedGuid)
    $file = Join-Path $PSScriptRoot 'ma.txt'
    Write-Host ''
    Write-Host 'Chép ma.txt sang thư mục gói ở máy kia. Ai có mã đều xem được danh sách và xin dùng thiết bị.' -ForegroundColor Yellow
    Write-Host 'Máy kia chọn thiết bị nào thì cửa sổ này hỏi bạn. Nhấn Ctrl+C để thôi chia sẻ.' -ForegroundColor Green
    try { & (Join-Path $PSScriptRoot 'usb-share.exe') offer --usbipd $Usbipd --code-file $file }
    finally {
        # Trả thiết bị lại cho Windows, kể cả khi nhấn Ctrl+C.
        Remove-Item $file -ErrorAction SilentlyContinue
        Get-UsbDevice | Where-Object { $_.PersistedGuid -and $before -notcontains $_.PersistedGuid } | ForEach-Object {
            & $Usbipd unbind --guid $_.PersistedGuid
            Write-Host "Đã trả lại: $($_.Description)"
        }
    }
}

function Clear-Share {
    if (-not (Test-Path $Usbipd)) { Write-Host 'Máy này không có usbipd-win, không cần dọn.'; return }
    if ((Read-Host 'Thôi chia sẻ mọi thiết bị và gỡ usbipd-win? Gõ GO để tiếp tục') -cne 'GO') { return }
    Invoke-Usbipd unbind --all
    $p = Start-Process msiexec.exe -ArgumentList '/x', "`"$msi`"", '/passive', '/norestart' -Wait -PassThru
    if ($p.ExitCode -and $p.ExitCode -ne 3010) { throw "Gỡ không được, mã $($p.ExitCode). Hãy gỡ trong Settings > Apps" }
    Write-Host 'Đã gỡ usbipd-win. Nên khởi động lại Windows.'
}

if (-not (Test-Admin)) {
    # Nói rõ thư mục, vì System32 của tiến trình 32-bit không phải System32 của Windows.
    $system = if ([Environment]::Is64BitProcess -or -not [Environment]::Is64BitOperatingSystem) { 'System32' } else { 'SysWOW64' }
    $shell = "$env:windir\$system\WindowsPowerShell\v1.0\powershell.exe"
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"")
    if ($Clean) { $a += '-Clean' }
    Start-Process $shell -Verb RunAs -ArgumentList $a
    return
}
try { if ($Clean) { Clear-Share } else { Start-Share } }
catch { Write-Host "Lỗi: $($_.Exception.Message)" -ForegroundColor Red }
Read-Host 'Nhấn Enter để đóng' | Out-Null
