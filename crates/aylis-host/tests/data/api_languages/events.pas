unit principal;

{$mode objfpc}{$H+}

interface

uses
  fpjson, aylis, ayliscomponents;

type
  TDmPrincipal = class(TDmPrincipalBase)
  published
    procedure tmrAviso_timer(Sender: TTimer);
  end;

var
  dmPrincipal: TDmPrincipal;

implementation

procedure TDmPrincipal.tmrAviso_timer(Sender: TTimer);
begin
  Aylis.ApiSend('avisos', 'tique');
end;

initialization
  RegisterForm(TDmPrincipal, 'dmPrincipal', @dmPrincipal);
end.
