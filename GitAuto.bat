@echo off
setlocal

:: 获取 Git 用户名，如果没有配置则默认显示 UnknownUser
for /f "tokens=*" %%a in ('git config --global --get user.name') do set GITHUB_USER=%%a
if not defined GITHUB_USER set GITHUB_USER=UnknownUser

:: 获取当前系统时间并调整格式 (YYYY-MM-DD HH:MM)
:: Use PowerShell instead of wmic, which is removed from recent Windows 11 builds.
for /f "usebackq tokens=*" %%a in (`powershell -NoProfile -Command "Get-Date -Format 'yyyy-MM-dd HH:mm'"`) do set "SHORT_TIME=%%a"

:: 执行 Git 命令
echo Running git status...
git status
echo Running git add...
git add .

:: 检查是否有需要提交的更改
git diff-index --quiet HEAD --
if %errorlevel% equ 0 (
    echo No changes to commit.
) else (
    echo Running git commit...
    :: 优雅融合：[Auto] 用户名@设备名 | 时间
    git commit -m "[Auto] %GITHUB_USER%@%COMPUTERNAME% | %SHORT_TIME%"
    echo Running git push...
    git push
)

endlocal
pause