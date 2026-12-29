# Chia sẻ một thiết bị USB của máy này qua usb-share. -Clean: thôi chia sẻ mọi thiết bị và gỡ usbipd-win.
param([switch]$Clean, [string]$Usbipd = "$env:ProgramFiles\usbipd-win\usbipd.exe")
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$msi = Join-Path $PSScriptRoot 'usbipd-win_5.3.0_x64.msi'
$sha = '1C984914AEC944DE19B64EFF232421439629699F8138E3DDC29301175BC6D938'

function Test-Admin {
    ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')
}

function Test-VirtualBox {
    (Test-Path 'HKLM:\SOFTWARE\Oracle\VirtualBox') -or (Test-Path "$env:ProgramFiles\Oracle\VirtualBox")
}

# Chạy usbipd và dừng nếu nó báo lỗi.
function Invoke-Usbipd {
    & $Usbipd @args
    if ($LASTEXITCODE) { throw "usbipd $args dừng với mã $LASTEXITCODE" }
}

function Get-UsbDevice {
    $state = (Invoke-Usbipd state | Out-String | ConvertFrom-Json)
    @($state.Devices | Where-Object BusId)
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
    Close-Port

    $devices = Get-UsbDevice
    if (-not $devices.Count) { throw 'Không thấy thiết bị USB nào' }
    Write-Host ''
    Write-Host 'Thiết bị USB của máy này:'
    foreach ($d in $devices) { Write-Host ('  {0,-6} {1}' -f $d.BusId, $d.Description) }
    $bus = (Read-Host 'Gõ số busid của webcam, ví dụ 1-4').Trim()
    $device = $devices | Where-Object BusId -eq $bus
    if (-not $device) { throw "Không có thiết bị '$bus'" }
    # Tách nhầm bàn phím, chuột hay ổ đĩa thì máy có thể không điều khiển được hoặc mất dữ liệu.
    if ($device.Description -match 'Input|Keyboard|Mouse|Storage|SCSI|Hub|Bluetooth|Ethernet|Network|Wi-?Fi|Wireless') {
        Write-Host "'$($device.Description)' có thể là bàn phím, chuột, ổ đĩa hoặc mạng. Chia sẻ thì máy này mất nó." -ForegroundColor Red
        if ((Read-Host 'Gõ VAN CHIA SE nếu chắc chắn') -cne 'VAN CHIA SE') { return }
    }

    Write-Host ''
    Write-Host "Chia sẻ $bus. Đóng mọi phần mềm đang dùng nó. Nhấn Ctrl+C để thôi." -ForegroundColor Green
    try {
        Invoke-Usbipd bind --busid $bus
        & (Join-Path $PSScriptRoot 'usb-share.exe') share $bus | ForEach-Object {
            $line = "$_"
            if ($line.StartsWith("M$([char]0xC3) ")) {
                $code = $line.Substring(3)
                Set-Content (Join-Path $PSScriptRoot 'ma.txt') $code -Encoding ascii
                Write-Host "Mã đã ghi vào ma.txt. Ai có mã đều dùng được thiết bị, tới khi cửa sổ này dừng:" -ForegroundColor Yellow
                Write-Host $code
            }
            else { Write-Host $line }
        }
    }
    finally {
        # Trả thiết bị lại cho Windows, kể cả khi nhấn Ctrl+C.
        & $Usbipd unbind --busid $bus
        Remove-Item (Join-Path $PSScriptRoot 'ma.txt') -ErrorAction SilentlyContinue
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
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"")
    if ($Clean) { $a += '-Clean' }
    Start-Process powershell.exe -Verb RunAs -ArgumentList $a
    return
}
try { if ($Clean) { Clear-Share } else { Start-Share } }
catch { Write-Host "Lỗi: $($_.Exception.Message)" -ForegroundColor Red }
Read-Host 'Nhấn Enter để đóng' | Out-Null
