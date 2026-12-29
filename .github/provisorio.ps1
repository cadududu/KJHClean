# Provisorio: como o comando do Windows pergunta pelos fixados do Iniciar.
$a = (Get-Command Export-StartLayout).ImplementingType.Assembly
$todos = [Reflection.BindingFlags]'Public,NonPublic,Instance,Static,DeclaredOnly'
foreach ($t in $a.GetTypes()) {
    if (-not ($t.IsInterface -or $t.Name -in 'ExportStartLayoutCommand', 'Utils')) { continue }
    "TIPO $($t.FullName) $($t.GUID) $($t.GetCustomAttributesData() -join ' ')"
    foreach ($m in $t.GetMethods($todos)) {
        "  $m impl=$($m.GetMethodImplementationFlags())"
        if ($t.IsInterface) { foreach ($p in @($m.ReturnParameter) + $m.GetParameters()) { "    $($p.Name) $($p.ParameterType) $($p.Attributes) $($p.GetCustomAttributesData() -join ' ')" } }
    }
}
foreach ($k in 'HKLM:\SOFTWARE\Classes\CLSID\{75AB852C-0441-46D4-A205-EF0A33F98255}') { Get-Item $k; Get-ChildItem $k -Recurse | Out-String }
