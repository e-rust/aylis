### Conectar e desconectar

No `on_disconnect`, o `device_name` ainda é o do controle que saiu (na consulta seguinte fica
vazio). Sem controle conectado, o componente confere a cada meio segundo; com um, a cada quadro;
onde a plataforma não tem controles (iOS), não consulta.
