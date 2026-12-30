param($nome)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$i = New-Object Windows.Forms.NotifyIcon; $i.Icon = [Drawing.SystemIcons]::Information; $i.Text = 'Programa de teste'
$m = New-Object Windows.Forms.ContextMenuStrip; foreach ($t in 'Menu do programa', 'Sair daqui') { [void]$m.Items.Add($t) }
$i.ContextMenuStrip = $m; $i.Visible = $true
$i.add_MouseClick({ "clique $($_.Button)" >> $nome }); $i.add_MouseDoubleClick({ "duplo $($_.Button)" >> $nome })
[Windows.Forms.Application]::Run()
