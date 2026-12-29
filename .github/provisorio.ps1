# Provisorio: como o comando do Windows pergunta pelos fixados do Iniciar.
$c = Get-Command Export-StartLayout
"modulo $($c.ModuleName) $($c.CommandType) $($c.DLL) $($c.ImplementingType)"
Get-ChildItem (Split-Path (Get-Module StartLayout -ListAvailable).Path) -Recurse | % FullName
foreach ($t in $c.ImplementingType.Assembly.GetTypes()) {
    if (-not $t.IsImport) { "tipo $($t.FullName)"; continue }
    "COM $($t.FullName) $($t.GUID) interface=$($t.IsInterface) $($t.GetCustomAttributesData() -join ' ')"
    foreach ($m in $t.GetMethods()) { "  $($m.MetadataToken) $m impl=$($m.GetMethodImplementationFlags())"; foreach ($p in @($m.ReturnParameter) + $m.GetParameters()) { "    $($p.Name) $($p.ParameterType) $($p.Attributes) $($p.GetCustomAttributesData() -join ' ')" } }
}
